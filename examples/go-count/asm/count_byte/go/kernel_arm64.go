//go:build arm64

package aacountbyte

//go:noescape
func asm_aarch64_neon(buf []uint8, needle uint8) int

var Variants = []Variant{
	{Name: "asm:aarch64-neon", Available: true, Fn: asm_aarch64_neon},
}
