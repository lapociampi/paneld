/* JPEG decoding for video frames, on libjpeg-turbo (ADR 0026).
 *
 * A small C layer over the libjpeg API: libjpeg reports errors by
 * longjmp, which must never cross Rust frames, so every call that can
 * fail sets its own setjmp here and returns -1 instead. Nothing in
 * here touches LVGL; a decoder may live on any one thread at a time.
 */
#ifndef PANELD_JPEG_H
#define PANELD_JPEG_H

#include <stddef.h>
#include <stdint.h>

typedef struct paneld_jpeg paneld_jpeg;

/* Output pixel layouts (what LVGL calls them). */
#define PANELD_JPEG_XRGB8888 0 /* B, G, R, 0xFF in memory */
#define PANELD_JPEG_RGB565 1   /* 16-bit little-endian, R in the top 5 bits */

/* The largest picture read (before scaling): 16 Mpx, a 4096x4096
 * camera. Larger ones are refused at the header. */
#define PANELD_JPEG_MAX_INPUT_PIXELS (4096ULL * 4096ULL)

/* A decoder, reused frame after frame; NULL when out of memory. */
paneld_jpeg * paneld_jpeg_new(void);
void paneld_jpeg_free(paneld_jpeg * j);

/* Read the header of the JPEG in `data`: its full size. Refused: not
 * 8-bit, lossless, or over PANELD_JPEG_MAX_INPUT_PIXELS. `data` must
 * stay valid until paneld_jpeg_finish or paneld_jpeg_abort. 0, or -1
 * (see paneld_jpeg_error; the decoder is ready for the next frame). */
int paneld_jpeg_header(paneld_jpeg * j, const uint8_t * data, size_t len, uint32_t * width, uint32_t * height);

/* Set how the read picture decodes: at `eighths`/8 of its size (1, 2,
 * 4 or 8: the scales with a fast inverse DCT), into `format`. Writes
 * the size it will decode to. 0, or -1. */
int paneld_jpeg_scale(paneld_jpeg * j, int eighths, int format, uint32_t * out_w, uint32_t * out_h);

/* Decode the started picture into `out`: out_h rows of `stride` bytes
 * (at least out_w x 4 or x 2). 0, or -1. */
int paneld_jpeg_finish(paneld_jpeg * j, uint8_t * out, size_t stride);

/* Drop a started picture without decoding it. */
void paneld_jpeg_abort(paneld_jpeg * j);

/* The last error, as libjpeg words it. */
const char * paneld_jpeg_error(const paneld_jpeg * j);

#endif
