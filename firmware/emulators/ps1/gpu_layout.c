/* SPDX-License-Identifier: GPL-3.0-or-later */

#include <stddef.h>
#include "plugins/gpulib/gpu.h"

void kameno_gpu_layout(size_t out[6])
{
	out[0] = sizeof(struct psx_gpu);
	out[1] = offsetof(struct psx_gpu, vram);
	out[2] = offsetof(struct psx_gpu, screen);
	out[3] = offsetof(struct psx_gpu, state);
	out[4] = offsetof(struct psx_gpu, frameskip);
	out[5] = offsetof(struct psx_gpu, async);
}
