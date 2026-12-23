#include "textflag.h"

TEXT ·asm_aarch64_neon(SB), NOSPLIT, $0-40
	MOVD buf_base+0(FP), R0
	MOVD buf_len+8(FP), R1
	MOVBU needle+24(FP), R2
	VDUP R2, V0.B16
	MOVD $0, R9
outer:
	CMP $16, R1
	BLO tail
	LSR $4, R1, R10
	MOVD $255, R11
	CMP R11, R10
	CSEL LO, R10, R11, R10
	VEOR V2.B16, V2.B16, V2.B16
inner:
	VLD1.P 16(R0), [V1.B16]
	VCMEQ V0.B16, V1.B16, V1.B16
	VSUB V1.B16, V2.B16, V2.B16
	SUB $16, R1, R1
	SUBS $1, R10, R10
	BNE inner
	VUADDLV V2.B16, V3
	VMOV V3.H[0], R12
	ADD R12, R9, R9
	B outer
tail:
	CBZ R1, done
scalar:
	MOVBU.P 1(R0), R12
	CMP R2, R12
	CINC EQ, R9, R9
	SUBS $1, R1, R1
	BNE scalar
done:
	MOVD R9, ret+32(FP)
	RET
