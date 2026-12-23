//go:build amd64

package {{package}}

{{decls}}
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
	set(bit(d1, 26), {{sse2}})
	set(bit(c1, 9), {{ssse3}})
	set(bit(c1, 19), {{sse41}})
	set(bit(c1, 20), {{sse42}})
	set(bit(c1, 23), {{popcnt}})
	set(bit(c1, 28) && ymm, {{avx}})
	set(bit(c1, 12) && ymm, {{fma}})
	if max >= 7 {
		_, b7, _, _ := aaCpuid(7, 0)
		set(bit(b7, 5) && ymm, {{avx2}})
		set(bit(b7, 3), {{bmi1}})
		set(bit(b7, 8), {{bmi2}})
		set(bit(b7, 16) && zmm, {{avx512f}})
		set(bit(b7, 30) && zmm, {{avx512bw}})
		set(bit(b7, 28) && zmm, {{avx512cd}})
		set(bit(b7, 17) && zmm, {{avx512dq}})
		set(bit(b7, 31) && zmm, {{avx512vl}})
	}
	if ext, _, _, _ := aaCpuid(0x80000000, 0); ext >= 0x80000001 {
		_, _, c8, _ := aaCpuid(0x80000001, 0)
		set(bit(c8, 5), {{lzcnt}})
	}
	return f
}()

func aaHas(mask uint64) bool { return aaFeatures&mask == mask }

var Variants = []Variant{
{{rows}}}
