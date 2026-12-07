/* Mesa spike: one shaded triangle drawn by Mesa's softpipe into a memory buffer on SerenityOS, written out as
 * a PPM, plus a rough frame time. OpenGL 3.3 core through OSMesa: no window system involved. */
#define GL_GLEXT_PROTOTYPES 1
#include <GL/osmesa.h>
#include <GL/glext.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

static double now_ms(void)
{
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return ts.tv_sec * 1000.0 + ts.tv_nsec / 1.0e6;
}

static GLuint shader(GLenum type, char const* source)
{
    GLuint s = glCreateShader(type);
    glShaderSource(s, 1, &source, NULL);
    glCompileShader(s);
    GLint ok = 0;
    glGetShaderiv(s, GL_COMPILE_STATUS, &ok);
    if (!ok) {
        char log[1024];
        glGetShaderInfoLog(s, sizeof log, NULL, log);
        printf("shader compile failed: %s\n", log);
        exit(3);
    }
    return s;
}

int main(int argc, char** argv)
{
    int w = argc > 2 ? atoi(argv[1]) : 640, h = argc > 2 ? atoi(argv[2]) : 480;
    char const* out = argc > 3 ? argv[3] : "/home/anon/tri.ppm";
    int const attribs[] = { OSMESA_FORMAT, OSMESA_RGBA, OSMESA_DEPTH_BITS, 24, OSMESA_PROFILE, OSMESA_CORE_PROFILE,
        OSMESA_CONTEXT_MAJOR_VERSION, 3, OSMESA_CONTEXT_MINOR_VERSION, 3, 0 };
    OSMesaContext ctx = OSMesaCreateContextAttribs(attribs, NULL);
    if (!ctx) { printf("OSMesaCreateContextAttribs failed\n"); return 1; }
    unsigned char* pixels = calloc((size_t)w * h, 4);
    if (!OSMesaMakeCurrent(ctx, pixels, GL_UNSIGNED_BYTE, w, h)) { printf("OSMesaMakeCurrent failed\n"); return 2; }
    printf("GL_VENDOR   %s\nGL_RENDERER %s\nGL_VERSION  %s\nGLSL        %s\n", glGetString(GL_VENDOR), glGetString(GL_RENDERER),
        glGetString(GL_VERSION), glGetString(GL_SHADING_LANGUAGE_VERSION));
    GLint samples = 0;
    glGetIntegerv(GL_MAX_SAMPLES, &samples);
    printf("GL_MAX_SAMPLES %d\n", samples);

    GLuint vs = shader(GL_VERTEX_SHADER,
        "#version 330 core\nlayout(location=0) in vec2 p; layout(location=1) in vec3 c; out vec3 v; uniform float t;\n"
        "void main(){ float s=sin(t), k=cos(t); v=c; gl_Position=vec4(p.x*k-p.y*s, p.x*s+p.y*k, 0.0, 1.0); }\n");
    GLuint fs = shader(GL_FRAGMENT_SHADER,
        "#version 330 core\nin vec3 v; out vec4 o; void main(){ o=vec4(v,1.0); }\n");
    GLuint prog = glCreateProgram();
    glAttachShader(prog, vs); glAttachShader(prog, fs); glLinkProgram(prog);
    GLint ok = 0; glGetProgramiv(prog, GL_LINK_STATUS, &ok);
    if (!ok) { printf("program link failed\n"); return 4; }
    static float const verts[] = { -0.8f, -0.7f, 1, 0, 0,   0.8f, -0.7f, 0, 1, 0,   0.0f, 0.8f, 0, 0, 1 };
    GLuint vao, vbo;
    glGenVertexArrays(1, &vao); glBindVertexArray(vao);
    glGenBuffers(1, &vbo); glBindBuffer(GL_ARRAY_BUFFER, vbo);
    glBufferData(GL_ARRAY_BUFFER, sizeof verts, verts, GL_STATIC_DRAW);
    glVertexAttribPointer(0, 2, GL_FLOAT, GL_FALSE, 5 * sizeof(float), (void*)0); glEnableVertexAttribArray(0);
    glVertexAttribPointer(1, 3, GL_FLOAT, GL_FALSE, 5 * sizeof(float), (void*)(2 * sizeof(float))); glEnableVertexAttribArray(1);
    glUseProgram(prog);
    glViewport(0, 0, w, h);
    glEnable(GL_DEPTH_TEST);
    GLint t_loc = glGetUniformLocation(prog, "t");

    int const frames = 20;
    double t0 = now_ms();
    for (int i = 0; i < frames; ++i) {
        glUniform1f(t_loc, i == frames - 1 ? 0.0f : 0.05f * i);
        glClearColor(0.118f, 0.118f, 0.118f, 1.0f);
        glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
        glDrawArrays(GL_TRIANGLES, 0, 3);
        glFinish();
    }
    double ms = (now_ms() - t0) / frames;
    printf("size %dx%d, %d frames, %.2f ms per frame\nglGetError 0x%x\n", w, h, frames, ms, glGetError());

    FILE* f = fopen(out, "wb");
    if (!f) { printf("cannot write %s\n", out); return 5; }
    fprintf(f, "P6\n%d %d\n255\n", w, h);
    for (int y = h - 1; y >= 0; --y)            /* OSMesa's rows run bottom-up by default */
        for (int x = 0; x < w; ++x)
            fwrite(pixels + 4 * ((size_t)y * w + x), 1, 3, f);
    fclose(f);
    unsigned char* c = pixels + 4 * ((size_t)(h / 2) * w + w / 2);
    printf("centre pixel rgba %d %d %d %d\nwrote %s\n", c[0], c[1], c[2], c[3], out);
    OSMesaDestroyContext(ctx);
    return 0;
}
