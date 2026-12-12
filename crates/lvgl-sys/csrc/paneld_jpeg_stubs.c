/* The 12- and 16-bit halves of libjpeg-turbo's decoder, which paneld
 * does not build (ADR 0026): `jdmaster.c` reaches them only for a
 * picture that is not 8-bit, which paneld_jpeg_header refuses first.
 * Should one be reached anyway, it is an error, not a crash. Saves
 * about the size of the 8-bit decoder again. */
#define JPEG_INTERNALS
#include <stdio.h>
#include "jpeglib.h"
#include "jerror.h"

#define REFUSE(name) \
    void name(j_decompress_ptr cinfo) { ERREXIT1(cinfo, JERR_BAD_PRECISION, cinfo->data_precision); }
#define REFUSE_BUF(name) \
    void name(j_decompress_ptr cinfo, boolean need_full_buffer) \
    { \
        (void)need_full_buffer; \
        ERREXIT1(cinfo, JERR_BAD_PRECISION, cinfo->data_precision); \
    }

REFUSE(j12init_1pass_quantizer)
REFUSE(j12init_2pass_quantizer)
REFUSE(j12init_color_deconverter)
REFUSE(j12init_inverse_dct)
REFUSE(j12init_lossless_decompressor)
REFUSE(j12init_merged_upsampler)
REFUSE(j12init_upsampler)
REFUSE(j16init_color_deconverter)
REFUSE(j16init_lossless_decompressor)
REFUSE(j16init_upsampler)
REFUSE_BUF(j12init_d_coef_controller)
REFUSE_BUF(j12init_d_diff_controller)
REFUSE_BUF(j12init_d_main_controller)
REFUSE_BUF(j12init_d_post_controller)
REFUSE_BUF(j16init_d_diff_controller)
REFUSE_BUF(j16init_d_main_controller)
REFUSE_BUF(j16init_d_post_controller)
