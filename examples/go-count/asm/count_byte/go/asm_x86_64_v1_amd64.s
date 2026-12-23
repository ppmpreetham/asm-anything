#include "textflag.h"

TEXT ·asm_x86_64_v1(SB), NOSPLIT, $0-40
	MOVQ buf_base+0(FP), SI
	MOVQ buf_len+8(FP), CX
	MOVBLZX needle+24(FP), AX
	MOVQ AX, X0
	PUNPCKLBW X0, X0
	PUNPCKLWL X0, X0
	PSHUFL $0, X0, X0
	PXOR X3, X3
	PXOR X4, X4
	XORQ DX, DX
outer:
	CMPQ CX, $16
	JB tail
	MOVQ CX, BX
	SHRQ $4, BX
	CMPQ BX, $255
	JBE ready
	MOVQ $255, BX
ready:
	PXOR X2, X2
inner:
	MOVOU (SI), X1
	PCMPEQB X0, X1
	PSUBB X1, X2
	ADDQ $16, SI
	SUBQ $16, CX
	DECQ BX
	JNZ inner
	PSADBW X3, X2
	PADDQ X2, X4
	JMP outer
tail:
	TESTQ CX, CX
	JZ done
scalar:
	MOVBLZX (SI), BX
	CMPB BL, AL
	JNE skip
	INCQ DX
skip:
	INCQ SI
	DECQ CX
	JNZ scalar
done:
	PSHUFL $0xee, X4, X1
	PADDQ X1, X4
	MOVQ X4, BX
	ADDQ BX, DX
	MOVQ DX, ret+32(FP)
	RET
