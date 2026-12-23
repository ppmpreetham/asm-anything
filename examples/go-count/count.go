package gocount

func CountByte(buf []byte, needle byte) int {
	n := 0
	for _, b := range buf {
		if b == needle {
			n++
		}
	}
	return n
}
