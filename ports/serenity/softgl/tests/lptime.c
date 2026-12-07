/* Mesa spike: where does a llvmpipe frame wait on SerenityOS? Times each GL call of a trivial frame, and the
 * cost of the OS primitives a threaded rasterizer leans on. */
#define GL_GLEXT_PROTOTYPES 1
#include <GL/gl.h>
#include <GL/glext.h>
#include <GL/osmesa.h>
#include <pthread.h>
#include <sched.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include <unistd.h>

static double now_ms(void)
{
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return ts.tv_sec * 1000.0 + ts.tv_nsec / 1e6;
}

static pthread_mutex_t m = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t c = PTHREAD_COND_INITIALIZER;
static int turn = 0, stop = 0;
static void* pong(void* arg)
{
    (void)arg;
    pthread_mutex_lock(&m);
    while (!stop) {
        while (turn != 1 && !stop)
            pthread_cond_wait(&c, &m);
        turn = 0;
        pthread_cond_broadcast(&c);
    }
    pthread_mutex_unlock(&m);
    return NULL;
}

static const char* VS = "#version 330 core\nvoid main(){vec2 p[3]=vec2[3](vec2(-0.8,-0.7),vec2(0.8,-0.7),vec2(0.0,0.8));gl_Position=vec4(p[gl_VertexID],0.0,1.0);}";
static const char* FS = "#version 330 core\nout vec4 o;void main(){o=vec4(1.0,0.5,0.2,1.0);}";

int main(void)
{
    /* 1. OS primitives */
    pthread_t t;
    pthread_create(&t, NULL, pong, NULL);
    double a = now_ms();
    int n = 2000;
    pthread_mutex_lock(&m);
    for (int i = 0; i < n; ++i) {
        turn = 1;
        pthread_cond_broadcast(&c);
        while (turn != 0)
            pthread_cond_wait(&c, &m);
    }
    stop = 1;
    pthread_cond_broadcast(&c);
    pthread_mutex_unlock(&m);
    pthread_join(t, NULL);
    printf("thread round trip (cond signal + wait): %.1f us\n", (now_ms() - a) * 1000.0 / n);
    a = now_ms();
    for (int i = 0; i < 2000; ++i)
        sched_yield();
    printf("sched_yield: %.1f us\n", (now_ms() - a) * 1000.0 / 2000);
    a = now_ms();
    for (int i = 0; i < 20; ++i)
        usleep(100);
    printf("usleep(100): %.0f us\n", (now_ms() - a) * 1000.0 / 20);
    printf("cpus online: %ld\n", sysconf(_SC_NPROCESSORS_ONLN));

    /* 2. a trivial frame, call by call */
    int w = 640, h = 480;
    const int attribs[] = { OSMESA_FORMAT, OSMESA_RGBA, OSMESA_DEPTH_BITS, 24, OSMESA_PROFILE, OSMESA_CORE_PROFILE,
        OSMESA_CONTEXT_MAJOR_VERSION, 3, OSMESA_CONTEXT_MINOR_VERSION, 3, 0 };
    OSMesaContext ctx = OSMesaCreateContextAttribs(attribs, NULL);
    unsigned char* buf = malloc((size_t)w * h * 4);
    if (!ctx || !OSMesaMakeCurrent(ctx, buf, GL_UNSIGNED_BYTE, w, h)) {
        printf("no context\n");
        return 1;
    }
    printf("%s\n", (const char*)glGetString(GL_RENDERER));
    GLuint vs = glCreateShader(GL_VERTEX_SHADER), fs = glCreateShader(GL_FRAGMENT_SHADER), p = glCreateProgram(), vao;
    glShaderSource(vs, 1, &VS, NULL);
    glCompileShader(vs);
    glShaderSource(fs, 1, &FS, NULL);
    glCompileShader(fs);
    glAttachShader(p, vs);
    glAttachShader(p, fs);
    glLinkProgram(p);
    glUseProgram(p);
    glGenVertexArrays(1, &vao);
    glBindVertexArray(vao);
    glViewport(0, 0, w, h);
    double tc = 0, td = 0, tf = 0;
    int frames = 50;
    for (int i = -3; i < frames; ++i) { /* three warm-up frames (shader compile) are not counted */
        double t0 = now_ms();
        glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
        double t1 = now_ms();
        glDrawArrays(GL_TRIANGLES, 0, 3);
        double t2 = now_ms();
        glFinish();
        double t3 = now_ms();
        if (i >= 0) {
            tc += t1 - t0;
            td += t2 - t1;
            tf += t3 - t2;
        }
    }
    printf("per frame: glClear %.3f ms, glDrawArrays %.3f ms, glFinish %.3f ms\n", tc / frames, td / frames, tf / frames);
    return 0;
}
