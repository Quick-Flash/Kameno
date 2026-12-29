/* SPDX-License-Identifier: GPL-3.0-or-later */

/* Wires the core to the Rust host: configuration, start order and the
   callbacks the core expects of a frontend. Nothing here touches hardware.
   The order follows PCSX ReARMed's frontend (main.c, libretro.c). */

#include <stddef.h>
#include <string.h>
#include <stdio.h>
#include <stdarg.h>

#include "libpcsxcore/misc.h"
#include "libpcsxcore/plugins.h"
#include "libpcsxcore/psxcounters.h"
#include "libpcsxcore/psxdma.h"
#include "libpcsxcore/psxevents.h"
#include "libpcsxcore/psxhw.h"
#include "libpcsxcore/psxmem_map.h"
#include "libpcsxcore/r3000a.h"
#include "libpcsxcore/sio.h"
#include "libpcsxcore/cdrom-async.h"
#include "libpcsxcore/spu.h"
#include "libpcsxcore/database.h"
#include "psemu_plugin_defs.h"
#include "frontend/plugin.h"
#include "frontend/plugin_lib.h"
#ifdef RV32REC
#include "rv32rec/rv32rec_gte.h"
void kameno_mdec_pie_used(void) { rv32rec_gte_pie_used(); }
#endif
#include "plugins/dfsound/out.h"
#include "plugins/dfsound/spu_config.h"

/* src/lib.rs */
void ps1_host_log(const char *line);
void ps1_host_mode(int width, int height);
void ps1_host_flip(const void *vram, int offset, int rgb24, int x, int y, int w, int h);
void *ps1_host_map(unsigned int size);
void ps1_host_unmap(void *ptr);
void ps1_host_sound(const void *samples, int bytes);
int ps1_cdr_alloc(void);
void ps1_cdr_free(void);

/* what plugin.c reads for the pads */
/* declared by psemu_plugin_defs.h and plugin_lib.h */
int in_type[8], in_analog_left[8][2], in_analog_right[8][2], in_mouse[8][2];
unsigned short in_keystate[8];
int multitap1, multitap2;

static void vout_set_mode(int w, int h, int raw_w, int raw_h, int bpp)
{
	ps1_host_mode(w, h);
}

static void vout_flip(const void *vram, int offset, int bgr24, int x, int y, int w, int h, int dims_changed)
{
	ps1_host_flip(vram, offset, bgr24, x, y, w, h);
}

static int vout_open(void) { return 0; }
static void vout_close(void) {}
static void cspace_blit(void *dst, const void *src, int bytes) {}
void gpu_state_change(int what, int cycles);

/* gpulib maps video memory again when it gets these callbacks, and goes on
   without it if that fails. */
static int map_failed;
static void *gpu_map(unsigned int size)
{
	void *ptr = ps1_host_map(size);
	if (!ptr)
		map_failed = 1;
	return ptr;
}
static void gpu_unmap(void *ptr, unsigned int size) { ps1_host_unmap(ptr); }

#ifdef USE_ASYNC_GPU
/* The GPU worker runs on the other core (src/threads.rs). */
int pcsxr_sthread_core_count = 2;
extern int kameno_flip(const struct pl_vout_frame *frame);
extern int gpu_async_backlog(void);
static const struct pl_vout_async queued_flips = { .flip = kameno_flip };
#endif

struct rearmed_cbs pl_rearmed_cbs = {
#ifdef USE_ASYNC_GPU
	.pl_vout_async = &queued_flips,
#endif
	.pl_vout_open = vout_open,
	.pl_vout_set_mode = vout_set_mode,
	.pl_vout_flip = vout_flip,
	.pl_vout_close = vout_close,
	.cspace_blit = cspace_blit,
	.mmap = gpu_map,
	.munmap = gpu_unmap,
	.gpu_state_change = gpu_state_change,
	.gpu_hcnt = &hSyncCount,
	.gpu_frame_count = &frame_counter,
	.ilace_mode = 2, /* GPU_ILACE_BOB */
};

void pl_frame_limit(void) { psxRegs.stop++; }
void pl_timing_prepare(int is_pal) {}
void pl_gun_byte2(int port, unsigned char byte) {}
void plat_trigger_vibrate(int pad, int low, int high) {}

static void log_line(const char *fmt, va_list list)
{
	char line[160];
	vsnprintf(line, sizeof(line), fmt, list);
	ps1_host_log(line);
}

void SysPrintf(const char *fmt, ...)
{
	va_list list;
	va_start(list, fmt);
	log_line(fmt, list);
	va_end(list);
}

void SysMessage(const char *fmt, ...)
{
	va_list list;
	va_start(list, fmt);
	log_line(fmt, list);
	va_end(list);
}

/* built-in plugins only */
void *SysLoadLibrary(const char *lib)
{
	return (void *)(uintptr_t)(PLUGIN_DL_BASE + (strstr(lib, "spu") ? PLUGIN_SPU : PLUGIN_GPU));
}
void *SysLoadSym(void *lib, const char *sym) { return plugin_link((uintptr_t)lib - PLUGIN_DL_BASE, sym); }
const char *SysLibError(void) { return NULL; }
void SysCloseLibrary(void *lib) {}

/* no save states yet */
static void *save_open(const char *name, const char *mode) { return NULL; }
static int save_read(void *file, void *buf, u32 len) { return 0; }
static int save_write(void *file, const void *buf, u32 len) { return 0; }
static long save_seek(void *file, long offs, int whence) { return 0; }
static void save_close(void *file) {}
struct PcsxSaveFuncs SaveFuncs = { save_open, save_read, save_write, save_seek, save_close };

/* the SPU's samples go to the host */
static int snd_init(void) { return 0; }
static void snd_finish(void) {}
static int snd_busy(void) { return 0; }
static void snd_feed(void *data, int bytes) { ps1_host_sound(data, bytes); }
void out_register_libretro(struct out_driver *drv)
{
	drv->name = "kameno";
	drv->init = snd_init;
	drv->finish = snd_finish;
	drv->busy = snd_busy;
	drv->feed = snd_feed;
}

static void *map(unsigned long addr, size_t size, enum psxMapTag tag, int *can_retry)
{
	void *ptr = ps1_host_map(size);
	*can_retry = 0;
	return ptr ? ptr : (void *)-1;
}

static void unmap(void *ptr, size_t size, enum psxMapTag tag) { ps1_host_unmap(ptr); }

/* 0, or the step that failed. Call once per boot. */
int ps1_start(void)
{
	psxMapHook = map;
	psxUnmapHook = unmap;

	SetIsoFile("disc");
	memset(&Config, 0, sizeof(Config));
	strcpy(Config.Gpu, "builtin_gpu");
	strcpy(Config.Spu, "builtin_spu");
	strcpy(Config.PluginsDir, ".");
	strcpy(Config.Bios[0], "HLE");
	strcpy(Config.Mcd1, "none");
	strcpy(Config.Mcd2, "none");
	Config.PsxAuto = 1;
	Config.cycle_multiplier = CYCLE_MULT_DEFAULT;
	Config.GpuListWalking = -1;
	Config.FractionalFramerate = -1;
	Config.AlternativeFlip = -1;
#ifdef RV32REC
	Config.Cpu = CPU_DYNAREC;
#else
	Config.Cpu = CPU_INTERPRETER;
#endif

	pl_rearmed_cbs.gpu_unai.lighting = 1;
	pl_rearmed_cbs.gpu_unai.blending = 1;
	pl_rearmed_cbs.dithering = 1;
#ifdef USE_ASYNC_GPU
	pl_rearmed_cbs.thread_rendering = 1;
	/* Auto frameskip: skip drawing a frame (at most one in a row) when the
	   GPU worker on core 1 is behind, so core 0 logic and audio stay at 60 Hz. */
	pl_rearmed_cbs.frameskip = -1;
#endif

	spu_config.iUseReverb = 0;
	spu_config.iUseInterpolation = 0;
	spu_config.iVolume = 768;
	spu_config.iUseThread = 0;

	in_type[0] = in_type[1] = PSE_PAD_TYPE_STANDARD;

	Mcd1Data = ps1_host_map(MCD_SIZE);
	Mcd2Data = ps1_host_map(MCD_SIZE);
	if (!Mcd1Data || !Mcd2Data || ps1_cdr_alloc() < 0) return 1;
	if (EmuInit() == -1) return 1;
	if (LoadPlugins() == -1) return 2;
	if (cdra_open() < 0) return 3;
	if (SPU_open() < 0) return 4;
	SPU_registerCallback(SPUirq);
	SPU_registerScheduleCb(SPUschedule);
	if (CheckCdrom() == -1) return 5;
	plugin_call_rearmed_cbs();
	if (map_failed) return 7;
	pl_timing_prepare(Config.PsxType);
	EmuReset();
	if (LoadCdromMainExe(NULL) != 0) return 6;
	return 0;
}

/* The card in slot 1, after a start. */
char *ps1_memory_card(void) { return Mcd1Data; }

#ifdef RV32REC
void rv32rec_gen_free(void);
#endif

/* Give back what ps1_start() and the frames took. The core's statics are
   renewed before the next start. */
void ps1_stop(void)
{
	SPU_close();
	cdra_close();
	ReleasePlugins();
	EmuShutdown();
	ps1_host_unmap(Mcd1Data);
	ps1_host_unmap(Mcd2Data);
	ps1_cdr_free();
#ifdef RV32REC
	rv32rec_gen_free();
#endif
}

/* A pad with sticks (left x, y, right x, y; 128 centred), or without one the
   digital pad. As a DualShock it starts digital: pad.c switches it to analog
   for the games that set it up. */
void ps1_sticks(const unsigned char *sticks)
{
	in_type[0] = sticks ? PSE_PAD_TYPE_ANALOGPAD : PSE_PAD_TYPE_STANDARD;
	if (!sticks)
		return;
	in_analog_left[0][0] = sticks[0];
	in_analog_left[0][1] = sticks[1];
	in_analog_right[0][0] = sticks[2];
	in_analog_right[0][1] = sticks[3];
}

/* Emulate up to the next vertical blank. `pad` has a bit per held button. */
void ps1_run_frame(unsigned int pad)
{
	in_keystate[0] = pad;
#ifdef USE_ASYNC_GPU
	pl_rearmed_cbs.fskip_advice = gpu_async_backlog();
#endif
	psxRegs.stop = 0;
	psxCpu->Execute(&psxRegs);
}

unsigned int ps1_pc(void) { return psxRegs.pc; }

/* Shims for Rust-ported libpcsxcore modules (src/mdec.rs). */
unsigned char *kameno_psx_ram(void) { return (unsigned char *)psxRegs.ptrs.psxM; }

void *kameno_dma_ram(unsigned int addr, unsigned int *words_max)
{
	void *ptr = getDmaRam(addr, words_max);
	return ptr == INVALID_PTR ? NULL : ptr;
}

void kameno_mdec_dma_clear(unsigned int channel)
{
	if (channel == 0)
		HW_DMA0_CHCR &= SWAP32(~0x01000000);
	else
		HW_DMA1_CHCR &= SWAP32(~0x01000000);
}

void kameno_mdec_dma_done(unsigned int channel)
{
	if (channel == 0) {
		if (HW_DMA0_CHCR & SWAP32(0x01000000)) {
			HW_DMA0_CHCR &= SWAP32(~0x01000000);
			DMA_INTERRUPT(0);
		}
	} else {
		if (HW_DMA1_CHCR & SWAP32(0x01000000)) {
			HW_DMA1_CHCR &= SWAP32(~0x01000000);
			DMA_INTERRUPT(1);
		}
	}
}

void kameno_mdec_schedule(unsigned int out_dma, unsigned int cycles)
{
	set_event(out_dma ? PSXINT_MDECOUTDMA : PSXINT_MDECINDMA, cycles);
}

void kameno_mdec_stall(unsigned int cycles)
{
	psxGteBusyRefresh(&psxRegs, cycles);
	psxRegs.cycle += cycles;
}

int kameno_mdec_bw(void) { return Config.Mdec; }

void kameno_gzfreeze(void *f, int Mode, void *ptr, unsigned int size)
{
	gzfreeze(ptr, size);
}

void kameno_gte_check_stall(unsigned int op_cycles)
{
	unsigned int left = psxRegs.gteBusyCycle - psxRegs.cycle;
	if (left <= 44)
		psxRegs.cycle = psxRegs.gteBusyCycle;
	psxRegs.gteBusyCycle = psxRegs.cycle + op_cycles;
}

void kameno_regs_layout(size_t out[10])
{
	out[0] = sizeof(psxRegisters);
	out[1] = offsetof(psxRegisters, CP0);
	out[2] = offsetof(psxRegisters, CP2);
	out[3] = offsetof(psxRegisters, pc);
	out[4] = offsetof(psxRegisters, cycle);
	out[5] = offsetof(psxRegisters, interrupt);
	out[6] = offsetof(psxRegisters, event_cycles);
	out[7] = offsetof(psxRegisters, next_interupt);
	out[8] = offsetof(psxRegisters, gpuIdleAfter);
	out[9] = offsetof(psxRegisters, ptrs);
}

void kameno_cpu_clear(unsigned int addr, unsigned int size)
{
	psxCpu->Clear(addr, size);
}

int kameno_gpu_list_walking(void)
{
	int v = Config.GpuListWalking;
	return v < 0 ? Config.hacks.gpu_slow_list_walking : v;
}

int kameno_gpu_timing_override(void)
{
	return Config.gpu_timing_override;
}

int kameno_psx_type(void) { return Config.PsxType; }

int kameno_fractional_framerate(void)
{
	return Config.FractionalFramerate >= 0
		? Config.FractionalFramerate
		: Config.hacks.fractional_Framerate;
}

int kameno_config_hle(void) { return Config.HLE; }
int kameno_config_cpu(void) { return Config.Cpu; }
void kameno_set_config_cpu(int cpu) { Config.Cpu = cpu; }
int kameno_config_slow_boot(void) { return Config.SlowBoot; }

void kameno_cpu_notify(int note)
{
	psxCpu->Notify((enum R3000Anote)note, NULL);
}

void kameno_load_bios(unsigned char *psx_r)
{
	size_t count = sizeof(Config.Bios) / sizeof(Config.Bios[0]);
	size_t i, r = Config.PsxRegion;
	char bios[1024];

	Config.HLE = TRUE;
	if (r >= count || !Config.Bios[r][0])
		r = 0;
	for (i = 0; i < count; i++, r++) {
		if (r >= count)
			r = 0;
		if (!Config.Bios[r][0] || strcmp(Config.Bios[r], "HLE") == 0)
			continue;
		snprintf(bios, sizeof(bios), "%s/%s", Config.BiosDir, Config.Bios[r]);
		FILE *f = fopen(bios, "rb");
		if (f == NULL)
			continue;
		size_t got = fread(psx_r, 1, 0x80000, f);
		fclose(f);
		if (got == 0x80000) {
			Config.HLE = FALSE;
			return;
		}
	}
	memset(psx_r, 0, 0x80000);
}

size_t kameno_pad_size(void) { return sizeof(PadDataS); }
int kameno_dualshock_init_analog(void) { return Config.hacks.dualshock_init_analog; }
