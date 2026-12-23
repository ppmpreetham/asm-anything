//go:build amd64

package aacountbyte

//go:noescape
func asm_x86_64_v1(buf []uint8, needle uint8) int

//go:noescape
func asm_x86_64_v3(buf []uint8, needle uint8) int

func aaCpuid(leaf, sub uint32) (a, b, c, d uint32)

func aaXgetbv() (lo, hi uint32)

var aaFeatures = func() uint64 {
	bit := func(v uint32, n uint) bool { return v>>n&1 == 1 }
	var f uint64
	max, _, _, _ := aaCpuid(0, 0)
	_, _, c1, d1 := aaCpuid(1, 0)
	var xcr0 uint32
	if bit(c1, 27) {
		xcr0, _ = aaXgetbv()
	}
	ymm, zmm := xcr0&6 == 6, xcr0&0xe6 == 0xe6
	set := func(ok bool, mask uint64) {
		if ok {
			f |= mask
		}
	}
	set(bit(d1, 26), 0x1)
	set(bit(c1, 9), 0x2)
	set(bit(c1, 19), 0x4)
	set(bit(c1, 20), 0x8)
	set(bit(c1, 23), 0x10)
	set(bit(c1, 28) && ymm, 0x20)
	set(bit(c1, 12) && ymm, 0x200)
	if max >= 7 {
		_, b7, _, _ := aaCpuid(7, 0)
		set(bit(b7, 5) && ymm, 0x40)
		set(bit(b7, 3), 0x80)
		set(bit(b7, 8), 0x100)
		set(bit(b7, 16) && zmm, 0x800)
		set(bit(b7, 30) && zmm, 0x1000)
		set(bit(b7, 28) && zmm, 0x2000)
		set(bit(b7, 17) && zmm, 0x4000)
		set(bit(b7, 31) && zmm, 0x8000)
	}
	if ext, _, _, _ := aaCpuid(0x80000000, 0); ext >= 0x80000001 {
		_, _, c8, _ := aaCpuid(0x80000001, 0)
		set(bit(c8, 5), 0x400)
	}
	return f
}()

func aaHas(mask uint64) bool { return aaFeatures&mask == mask }

var Variants = []Variant{
	{Name: "asm:x86_64-v1", Available: aaHas(0x1), Fn: asm_x86_64_v1},
	{Name: "asm:x86_64-v3", Available: aaHas(0x7ff), Fn: asm_x86_64_v3},
}
