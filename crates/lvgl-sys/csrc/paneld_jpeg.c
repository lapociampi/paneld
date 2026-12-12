/* JPEG decoding for video frames: see include/paneld_jpeg.h. */
#include <setjmp.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* For `master->lossless`, to refuse lossless pictures. */
#define JPEG_INTERNALS
#include "jpeglib.h"
#include "jerror.h"
#include "paneld_jpeg.h"

/* Limits for untrusted input: libjpeg's own memory pool, which bounds
 * the whole-picture arrays a progressive picture keeps (2 bytes per
 * coefficient: a 4K 4:2:0 picture needs about 24 MiB and decodes, a 4K
 * 4:4:4 one about 47 MiB and is refused), the scans of a progressive
 * picture (a crafted one can carry thousands, each a pass over the
 * coefficients), and the picture's size before scaling (a huge one
 * decoded at 1/8 still costs its full entropy decoding). */
#define MAX_MEMORY (32L * 1024 * 1024)
#define MAX_SCANS 64

struct paneld_jpeg {
    struct jpeg_decompress_struct cinfo;
    struct jpeg_error_mgr err;
    struct jpeg_progress_mgr progress;
    jmp_buf jump;
    int started;
    /* paneld_jpeg_scale set the output for the started picture. */
    int scaled;
    char message[JMSG_LENGTH_MAX];
};

static void on_error(j_common_ptr cinfo)
{
    paneld_jpeg * j = (paneld_jpeg *)cinfo->client_data;
    (*cinfo->err->format_message)(cinfo, j->message);
    longjmp(j->jump, 1);
}

/* Warnings are not printed. One that the data ended early is an
 * error: a cut picture would be shown half gray. Others (a few stray
 * bytes between markers) leave a picture that decodes. */
static void on_message(j_common_ptr cinfo, int level)
{
    if(level < 0 && cinfo->err->msg_code == JWRN_JPEG_EOF) {
        paneld_jpeg * j = (paneld_jpeg *)cinfo->client_data;
        (*cinfo->err->format_message)(cinfo, j->message);
        longjmp(j->jump, 1);
    }
}

static void on_progress(j_common_ptr cinfo)
{
    j_decompress_ptr d = (j_decompress_ptr)cinfo;
    if(d->progressive_mode && d->input_scan_number > MAX_SCANS) {
        paneld_jpeg * j = (paneld_jpeg *)cinfo->client_data;
        snprintf(j->message, sizeof j->message, "progressive JPEG with more than %d scans", MAX_SCANS);
        longjmp(j->jump, 1);
    }
}

paneld_jpeg * paneld_jpeg_new(void)
{
    paneld_jpeg * j = calloc(1, sizeof *j);
    if(j == NULL) return NULL;
    j->cinfo.err = jpeg_std_error(&j->err);
    j->err.error_exit = on_error;
    j->err.emit_message = on_message;
    j->cinfo.client_data = j;
    if(setjmp(j->jump)) {
        jpeg_destroy_decompress(&j->cinfo);
        free(j);
        return NULL;
    }
    jpeg_create_decompress(&j->cinfo);
    j->cinfo.mem->max_memory_to_use = MAX_MEMORY;
    j->progress.progress_monitor = on_progress;
    j->cinfo.progress = &j->progress;
    strcpy(j->message, "no error");
    return j;
}

void paneld_jpeg_free(paneld_jpeg * j)
{
    if(j == NULL) return;
    jpeg_destroy_decompress(&j->cinfo);
    free(j);
}

void paneld_jpeg_abort(paneld_jpeg * j)
{
    if(j->started) {
        jpeg_abort_decompress(&j->cinfo);
        j->started = 0;
    }
}

const char * paneld_jpeg_error(const paneld_jpeg * j)
{
    return j->message;
}

int paneld_jpeg_header(paneld_jpeg * j, const uint8_t * data, size_t len, uint32_t * width, uint32_t * height)
{
    j_decompress_ptr c = &j->cinfo;
    paneld_jpeg_abort(j);
    if(len == 0) {
        strcpy(j->message, "empty frame");
        return -1;
    }
    if(setjmp(j->jump)) {
        jpeg_abort_decompress(c);
        j->started = 0;
        return -1;
    }
    j->started = 1;
    j->scaled = 0;
    jpeg_mem_src(c, data, (unsigned long)len);
    jpeg_read_header(c, TRUE);
    const char * refused = NULL;
    if(c->data_precision != 8) refused = "only 8-bit JPEG is shown";
    else if(c->master->lossless) refused = "lossless JPEG is not shown";
    else if((uint64_t)c->image_width * c->image_height > PANELD_JPEG_MAX_INPUT_PIXELS) refused = "the picture is too large";
    if(refused != NULL) {
        snprintf(j->message, sizeof j->message, "%s (%ux%u, %d-bit)", refused, c->image_width, c->image_height,
                 c->data_precision);
        jpeg_abort_decompress(c);
        j->started = 0;
        return -1;
    }
    *width = c->image_width;
    *height = c->image_height;
    return 0;
}

int paneld_jpeg_scale(paneld_jpeg * j, int eighths, int format, uint32_t * out_w, uint32_t * out_h)
{
    j_decompress_ptr c = &j->cinfo;
    if(!j->started) {
        strcpy(j->message, "no picture started");
        return -1;
    }
    if((eighths != 1 && eighths != 2 && eighths != 4 && eighths != 8) ||
       (format != PANELD_JPEG_XRGB8888 && format != PANELD_JPEG_RGB565)) {
        strcpy(j->message, "bad scale or output format");
        paneld_jpeg_abort(j);
        return -1;
    }
    if(setjmp(j->jump)) {
        jpeg_abort_decompress(c);
        j->started = 0;
        return -1;
    }
    c->out_color_space = format == PANELD_JPEG_RGB565 ? JCS_RGB565 : JCS_EXT_BGRX;
    c->dither_mode = JDITHER_NONE;
    c->dct_method = JDCT_ISLOW;
    c->scale_num = (unsigned int)eighths;
    c->scale_denom = 8;
    jpeg_calc_output_dimensions(c);
    *out_w = c->output_width;
    *out_h = c->output_height;
    j->scaled = 1;
    return 0;
}

int paneld_jpeg_finish(paneld_jpeg * j, uint8_t * out, size_t stride)
{
    j_decompress_ptr c = &j->cinfo;
    if(!j->started || !j->scaled) {
        strcpy(j->message, "no picture started and scaled");
        paneld_jpeg_abort(j);
        return -1;
    }
    if(setjmp(j->jump)) {
        jpeg_abort_decompress(c);
        j->started = 0;
        return -1;
    }
    jpeg_start_decompress(c);
    while(c->output_scanline < c->output_height) {
        JSAMPROW row = out + (size_t)c->output_scanline * stride;
        jpeg_read_scanlines(c, &row, 1);
    }
    jpeg_finish_decompress(c);
    j->started = 0;
    return 0;
}
