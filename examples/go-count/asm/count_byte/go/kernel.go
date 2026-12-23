package aacountbyte

type Variant struct {
	Name      string
	Available bool
	Fn        func(buf []uint8, needle uint8) int
}

var Impl func(buf []uint8, needle uint8) int

func init() {
	for _, v := range Variants {
		if v.Available {
			Impl = v.Fn
			return
		}
	}
}
