#include <3ds.h>
#include <citro3d.h>
#include <stdio.h>
/* GPU tracing appends to the SD card with an open/write/flush/close per call.
   That is far too expensive to leave on the render hot path (three blocking SD
   writes per frame), so it is opt-in via sdmc:/3ds/ruffle/gpu_trace. */
static bool trace_enabled = false;
static void gpu_trace(const char *msg) {
    if (!trace_enabled) return;
    FILE *f = fopen("sdmc:/3ds/ruffle/gpu_trace.log", "a");
    if (f) {
        fprintf(f, "%s\n", msg);
        fflush(f);
        fclose(f);
    }
}
/* Init-stage logging is unconditional: it runs once per game launch, and the
   whole point is recording which stage failed on real hardware (#24). */
static void gpu_init_log(const char *msg) {
    FILE *f = fopen("sdmc:/3ds/ruffle/gpu_trace.log", "a");
    if (f) {
        fprintf(f, "%s\n", msg);
        fflush(f);
        fclose(f);
    }
}
#include <string.h>
#include "gpu_shader.h"

/* Vertices are in each draw's local space; the per-batch affine (RuffleBatch
   matrix) is applied by the vertex shader before the viewport projection. */
typedef struct { float x, y; u8 r, g, b, a; float u, v; } RuffleVertex;
typedef struct { u32 first, count, operation; float a, b, c, d, tx, ty; } RuffleBatch;
#define INITIAL_VERTICES 65535
#define MAX_VERTICES 786432
static C3D_RenderTarget* target;
static DVLB_s* shader;
static shaderProgram_s program;
static RuffleVertex* vertices;
static u32 vertex_cap;
static C3D_Mtx projection;
static int projection_uniform;
static int model_uniform;
static bool ready;

#define MAX_TEXTURES 128
typedef struct {u32 id; bool dirty; C3D_Tex texture;} TextureEntry;
static TextureEntry textures[MAX_TEXTURES];
void ruffle_gpu_sync(void);

static TextureEntry* find_texture(u32 id) {
    for (unsigned i=0;i<MAX_TEXTURES;++i) if (textures[i].id==id) return &textures[i];
    return NULL;
}

void ruffle_gpu_invalidate_texture(u32 id) {
    TextureEntry* entry=find_texture(id);
    if(entry) entry->dirty=true;
}

bool ruffle_gpu_texture(u32 id,const u8* source,u32 width,u32 height) {
    if(!ready||!id||!width||!height||width>1024||height>1024) return false;
    TextureEntry* entry=find_texture(id);
    if(entry&&!entry->dirty) return true;
    if(!entry) {
        for(unsigned i=0;i<MAX_TEXTURES;++i) if(!textures[i].id) {entry=&textures[i];break;}
        if(!entry) return false;
    } else {
        ruffle_gpu_sync();
        C3D_TexDelete(&entry->texture);
        entry->id=0;
    }
    u32 tw=8,th=8;
    while(tw<width) tw*=2;
    while(th<height) th*=2;
    if(!C3D_TexInit(&entry->texture,tw,th,GPU_RGBA8)) return false;
    u8* destination=entry->texture.data;
    for(u32 y=0;y<th;++y) for(u32 x=0;x<tw;++x) {
        u32 ty=th-1-y;
        u32 morton=0;
        for(u32 bit=0;bit<3;++bit) {
            morton|=((x>>bit)&1)<<(2*bit);
            morton|=((ty>>bit)&1)<<(2*bit+1);
        }
        u32 offset=(((ty>>3)*(tw>>3)+(x>>3))*64+morton)*4;
        /* Fill the entire POT texture; normalized repeat keeps the SWF period. */
        u32 sx=x*width/tw, sy=y*height/th;
        const u8* pixel=source+(sy*width+sx)*4;
        destination[offset]=pixel[3];destination[offset+1]=pixel[2];
        destination[offset+2]=pixel[1];destination[offset+3]=pixel[0];
    }
    C3D_TexFlush(&entry->texture);
    entry->id=id;entry->dirty=false;
    return true;
}

bool ruffle_gpu_init(void) {
    if (ready) return true;
    {
        FILE *flag = fopen("sdmc:/3ds/ruffle/gpu_trace", "r");
        if (flag) { trace_enabled = true; fclose(flag); }
    }
    gpu_init_log("gpu init: begin");
    if (!C3D_Init(0x100000)) { gpu_init_log("gpu init: C3D_Init failed"); return false; }
    gpu_init_log("gpu init: C3D_Init ok");
    vertex_cap = INITIAL_VERTICES;
    vertices = linearAlloc(sizeof(RuffleVertex) * vertex_cap);
    gpu_init_log(vertices ? "gpu init: linearAlloc ok" : "gpu init: linearAlloc failed");
    target = C3D_RenderTargetCreate(240, 400, GPU_RB_RGBA8, GPU_RB_DEPTH24_STENCIL8);
    gpu_init_log(target ? "gpu init: RenderTargetCreate ok" : "gpu init: RenderTargetCreate failed");
    shader = DVLB_ParseFile((u32*)gpu_shader, sizeof(gpu_shader));
    gpu_init_log(shader ? "gpu init: DVLB_ParseFile ok" : "gpu init: DVLB_ParseFile failed");
    if (!vertices || !target || !shader) {
        if (vertices) linearFree(vertices);
        if (target) C3D_RenderTargetDelete(target);
        if (shader) DVLB_Free(shader);
        vertices = NULL; vertex_cap = 0; target = NULL; shader = NULL;
        C3D_Fini();
        return false;
    }
    C3D_RenderTargetSetOutput(target, GFX_TOP, GFX_LEFT,
        GX_TRANSFER_FLIP_VERT(0) | GX_TRANSFER_OUT_TILED(0) |
        GX_TRANSFER_RAW_COPY(0) | GX_TRANSFER_IN_FORMAT(GX_TRANSFER_FMT_RGBA8) |
        GX_TRANSFER_OUT_FORMAT(GX_TRANSFER_FMT_RGB8) | GX_TRANSFER_SCALING(GX_TRANSFER_SCALE_NO));
    shaderProgramInit(&program);
    shaderProgramSetVsh(&program, &shader->DVLE[0]);
    projection_uniform = shaderInstanceGetUniformLocation(program.vertexShader, "projection");
    model_uniform = shaderInstanceGetUniformLocation(program.vertexShader, "model");
    Mtx_OrthoTilt(&projection, 0.0f, 400.0f, 240.0f, 0.0f, 0.0f, 1.0f, true);
    ready = true;
    gpu_init_log("gpu init: ready");
    return true;
}

bool ruffle_gpu_draw(const RuffleVertex* source, unsigned count, u32 clear,
                     const RuffleBatch* batches, unsigned batch_count) {
    if (!ready || count > MAX_VERTICES || count % 3) return false;
    for (unsigned i=0; i<batch_count; ++i) {
        if ((batches[i].operation&15)>5 || batches[i].first>count ||
            batches[i].count>count-batches[i].first) return false;
    }
    if (count > vertex_cap) {
        u32 next_cap = vertex_cap ? vertex_cap : INITIAL_VERTICES;
        while (next_cap < count) next_cap *= 2;
        if (next_cap > MAX_VERTICES) next_cap = MAX_VERTICES;
        ruffle_gpu_sync();
        RuffleVertex* grown = linearAlloc(sizeof(RuffleVertex) * next_cap);
        if (!grown) return false;
        linearFree(vertices);
        vertices = grown;
        vertex_cap = next_cap;
    }
    if (!C3D_FrameBegin(C3D_FRAME_SYNCDRAW)) return false;
    memcpy(vertices, source, count * sizeof(RuffleVertex));
    GSPGPU_FlushDataCache(vertices, count * sizeof(RuffleVertex));
    C3D_RenderTargetClear(target, C3D_CLEAR_ALL, clear, 0);
    C3D_FrameDrawOn(target);
    C3D_BindProgram(&program);
    C3D_CullFace(GPU_CULL_NONE);
    C3D_DepthTest(false, GPU_ALWAYS, GPU_WRITE_COLOR);
    C3D_AlphaTest(false, GPU_ALWAYS, 0);
    C3D_AlphaBlend(GPU_BLEND_ADD, GPU_BLEND_ADD,
        GPU_SRC_ALPHA, GPU_ONE_MINUS_SRC_ALPHA, GPU_ONE, GPU_ONE_MINUS_SRC_ALPHA);
    C3D_AttrInfo* attrs = C3D_GetAttrInfo();
    AttrInfo_Init(attrs);
    AttrInfo_AddLoader(attrs, 0, GPU_FLOAT, 2);
    AttrInfo_AddLoader(attrs, 1, GPU_UNSIGNED_BYTE, 4);
    AttrInfo_AddLoader(attrs, 2, GPU_FLOAT, 2);
    C3D_BufInfo* buffers = C3D_GetBufInfo();
    BufInfo_Init(buffers);
    BufInfo_Add(buffers, vertices, sizeof(RuffleVertex), 3, 0x210);
    C3D_TexEnv* env = C3D_GetTexEnv(0);
    C3D_TexEnvInit(env);
    C3D_TexEnvSrc(env, C3D_Both, GPU_PRIMARY_COLOR, 0, 0);
    C3D_TexEnvFunc(env, C3D_Both, GPU_REPLACE);
    C3D_FVUnifMtx4x4(GPU_VERTEX_SHADER, projection_uniform, &projection);
    int depth=0;
    C3D_StencilTest(false,GPU_ALWAYS,0,0xff,0);
    C3D_StencilOp(GPU_STENCIL_KEEP,GPU_STENCIL_KEEP,GPU_STENCIL_KEEP);
    for (unsigned i=0; i<batch_count; ++i) {
        const RuffleBatch* batch=&batches[i];
        switch (batch->operation&15) {
            case 0: {
                /* Apply this batch's local->viewport affine in the vertex shader. */
                C3D_FVUnifSet(GPU_VERTEX_SHADER, model_uniform,
                    batch->a, batch->c, batch->tx, 0.0f);
                C3D_FVUnifSet(GPU_VERTEX_SHADER, model_uniform + 1,
                    batch->b, batch->d, batch->ty, 0.0f);
                static C3D_BufInfo static_batch_buf;
                for(u32 offset=0;offset<batch->count;) {
                    u32 length=batch->count-offset;
                    if(length>65535) length=65535;
                    u32 start = batch->first + offset;
                    if (start + length <= 65535) {
                        C3D_DrawArrays(GPU_TRIANGLES, start, length);
                    } else {
                        BufInfo_Init(&static_batch_buf);
                        BufInfo_Add(&static_batch_buf, vertices + start, sizeof(RuffleVertex), 3, 0x210);
                        C3D_SetBufInfo(&static_batch_buf);
                        C3D_DrawArrays(GPU_TRIANGLES, 0, length);
                        C3D_SetBufInfo(buffers);
                    }
                    offset+=length;
                }
                break;
            }
            case 5: {
                u32 id=batch->operation>>8;
                u32 flags=(batch->operation>>4)&3;
                TextureEntry* texture=id?find_texture(id):NULL;
                C3D_TexEnvInit(env);
                if(texture) {
                    C3D_TexSetFilter(&texture->texture,(flags&1)?GPU_LINEAR:GPU_NEAREST,(flags&1)?GPU_LINEAR:GPU_NEAREST);
                    C3D_TexSetWrap(&texture->texture,(flags&2)?GPU_REPEAT:GPU_CLAMP_TO_EDGE,(flags&2)?GPU_REPEAT:GPU_CLAMP_TO_EDGE);
                    C3D_TexBind(0,&texture->texture);
                    C3D_TexEnvSrc(env,C3D_Both,GPU_TEXTURE0,GPU_PRIMARY_COLOR,0);
                    C3D_TexEnvFunc(env,C3D_Both,GPU_MODULATE);
                } else {
                    C3D_TexBind(0,NULL);
                    C3D_TexEnvSrc(env,C3D_Both,GPU_PRIMARY_COLOR,0,0);
                    C3D_TexEnvFunc(env,C3D_Both,GPU_REPLACE);
                }
                C3D_DirtyTexEnv(env);
                break;
            }
            case 1: /* Draw masker, incrementing only pixels at the parent level. */
                C3D_DepthTest(false,GPU_ALWAYS,0);
                C3D_StencilTest(true,GPU_EQUAL,depth,0xff,0xff);
                C3D_StencilOp(GPU_STENCIL_KEEP,GPU_STENCIL_KEEP,GPU_STENCIL_INCR);
                break;
            case 2: /* Draw children inside this mask. */
                ++depth;
                C3D_DepthTest(false,GPU_ALWAYS,GPU_WRITE_COLOR);
                C3D_StencilTest(true,GPU_EQUAL,depth,0xff,0);
                C3D_StencilOp(GPU_STENCIL_KEEP,GPU_STENCIL_KEEP,GPU_STENCIL_KEEP);
                break;
            case 3: /* Erase this mask with the original mask geometry. */
                C3D_DepthTest(false,GPU_ALWAYS,0);
                C3D_StencilTest(true,GPU_EQUAL,depth,0xff,0xff);
                C3D_StencilOp(GPU_STENCIL_KEEP,GPU_STENCIL_KEEP,GPU_STENCIL_DECR);
                break;
            case 4: /* Resume the parent level. */
                --depth;
                C3D_DepthTest(false,GPU_ALWAYS,GPU_WRITE_COLOR);
                C3D_StencilTest(depth>0,GPU_EQUAL,depth,0xff,0);
                C3D_StencilOp(GPU_STENCIL_KEEP,GPU_STENCIL_KEEP,GPU_STENCIL_KEEP);
                break;
        }
    }
    /* Vertex data and textures are already flushed to memory (below / on upload),
       so tell citro3d the command list is flushed and let it skip the full
       linear-heap data-cache sweep it otherwise does on every FrameEnd. */
    C3D_FrameEnd(GX_CMDLIST_FLUSH);
    return true;
}

void ruffle_gpu_sync(void) {
    if (!ready) return;
    /* Drain the GPU queue before the CPU touches GPU-visible memory. This is a
       dummy frame with no geometry, so skip the linear-heap sweep as well. */
    if (C3D_FrameBegin(0)) C3D_FrameEnd(GX_CMDLIST_FLUSH);
}

void ruffle_gpu_exit(void) {
    if (!ready) return;
    /* Wait for in-flight commands before releasing GPU-visible memory. */
    if (C3D_FrameBegin(0)) C3D_FrameEnd(GX_CMDLIST_FLUSH);
    C3D_RenderTargetDelete(target);
    for(unsigned i=0;i<MAX_TEXTURES;++i) if(textures[i].id) {
        C3D_TexDelete(&textures[i].texture);textures[i].id=0;
    }
    linearFree(vertices);
    shaderProgramFree(&program);
    DVLB_Free(shader);
    C3D_Fini();
    ready = false;
    vertices = NULL; vertex_cap = 0; target = NULL; shader = NULL;
}
