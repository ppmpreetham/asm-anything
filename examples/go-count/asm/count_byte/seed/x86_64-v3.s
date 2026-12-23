# example.com/gocount
example.com/gocount.CountByte STEXT nosplit size=41 args=0x20 locals=0x0 funcid=0x0 align=0x0
	0x0000 00000 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:3)	TEXT	example.com/gocount.CountByte(SB), NOSPLIT|NOFRAME|ABIInternal, $0-32
	0x0000 00000 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:3)	MOVQ	AX, example.com/gocount.buf+8(FP)
	0x0005 00005 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:3)	FUNCDATA	$0, gclocals·wvjpxkknJ4nY1JtrArJJaw==(SB)
	0x0005 00005 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:3)	FUNCDATA	$1, gclocals·J26BEvPExEQhJvjp9E8Whg==(SB)
	0x0005 00005 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:3)	FUNCDATA	$5, example.com/gocount.CountByte.arginfo1(SB)
	0x0005 00005 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:3)	FUNCDATA	$6, example.com/gocount.CountByte.argliveinfo(SB)
	0x0005 00005 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:3)	PCDATA	$3, $1
	0x0005 00005 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:5)	XORL	CX, CX
	0x0007 00007 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:5)	XORL	DX, DX
	0x0009 00009 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:5)	JMP	32
	0x000b 00011 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:5)	MOVBLZX	(AX)(CX*1), SI
	0x000f 00015 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:7)	LEAQ	1(DX), R8
	0x0013 00019 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:5)	INCQ	CX
	0x0016 00022 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:5)	CMPB	SIB, DIB
	0x0019 00025 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:7)	CMOVQEQ	R8, DX
	0x001d 00029 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:7)	NOP
	0x0020 00032 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:5)	CMPQ	BX, CX
	0x0023 00035 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:5)	JGT	11
	0x0025 00037 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:10)	MOVQ	DX, AX
	0x0028 00040 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:10)	RET
	0x0000 48 89 44 24 08 31 c9 31 d2 eb 15 0f b6 34 08 4c  H.D$.1.1.....4.L
	0x0010 8d 42 01 48 ff c1 40 38 fe 49 0f 44 d0 0f 1f 00  .B.H..@8.I.D....
	0x0020 48 39 cb 7f e6 48 89 d0 c3                       H9...H...
go:cuinfo.producer.example.com/gocount SDWARFCUINFO dupok size=0
	0x0000 72 65 67 61 62 69                                regabi
go:cuinfo.packagename.example.com/gocount SDWARFCUINFO dupok size=0
	0x0000 67 6f 63 6f 75 6e 74                             gocount
gclocals·wvjpxkknJ4nY1JtrArJJaw== SRODATA dupok size=10
	0x0000 02 00 00 00 01 00 00 00 01 00                    ..........
gclocals·J26BEvPExEQhJvjp9E8Whg== SRODATA dupok size=8
	0x0000 02 00 00 00 00 00 00 00                          ........
example.com/gocount.CountByte.arginfo1 SRODATA static dupok size=11
	0x0000 fe 00 08 08 08 10 08 fd 18 01 ff                 ...........
example.com/gocount.CountByte.argliveinfo SRODATA static dupok size=2
	0x0000 00 00                                            ..
