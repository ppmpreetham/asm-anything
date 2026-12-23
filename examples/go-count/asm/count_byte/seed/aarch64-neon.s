# example.com/gocount
example.com/gocount.CountByte STEXT size=64 args=0x20 locals=0x0 funcid=0x0 align=0x0 leaf
	0x0000 00000 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:3)	TEXT	example.com/gocount.CountByte(SB), LEAF|NOFRAME|ABIInternal, $0-32
	0x0000 00000 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:3)	MOVD	R0, example.com/gocount.buf(FP)
	0x0004 00004 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:3)	FUNCDATA	$0, gclocals·wvjpxkknJ4nY1JtrArJJaw==(SB)
	0x0004 00004 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:3)	FUNCDATA	$1, gclocals·J26BEvPExEQhJvjp9E8Whg==(SB)
	0x0004 00004 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:3)	FUNCDATA	$5, example.com/gocount.CountByte.arginfo1(SB)
	0x0004 00004 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:3)	FUNCDATA	$6, example.com/gocount.CountByte.argliveinfo(SB)
	0x0004 00004 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:3)	PCDATA	$3, $1
	0x0004 00004 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:5)	MOVD	ZR, R2
	0x0008 00008 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:7)	MOVD	ZR, R4
	0x000c 00012 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:5)	JMP	36
	0x0010 00016 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:5)	MOVBU	(R0)(R2), R5
	0x0014 00020 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:6)	MOVBU	R3, R6
	0x0018 00024 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:5)	ADD	$1, R2, R2
	0x001c 00028 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:6)	CMPW	R5, R6
	0x0020 00032 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:7)	CSINC	NE, R4, R4, R4
	0x0024 00036 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:5)	CMP	R2, R1
	0x0028 00040 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:5)	BGT	16
	0x002c 00044 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:10)	MOVD	R4, R0
	0x0030 00048 (C:/Users/ppmpr/OneDrive/Documents/GitHub/asm-anything/examples/go-count/count.go:10)	RET	(R30)
	0x0000 e0 07 00 f9 e2 03 1f aa e4 03 1f aa 06 00 00 14  ................
	0x0010 05 68 62 38 66 1c 40 d3 42 04 00 91 df 00 05 6b  .hb8f.@.B......k
	0x0020 84 14 84 9a 3f 00 02 eb 4c ff ff 54 e0 03 04 aa  ....?...L..T....
	0x0030 c0 03 5f d6 00 00 00 00 00 00 00 00 00 00 00 00  .._.............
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
