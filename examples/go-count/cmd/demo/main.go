package main

import (
	"fmt"
	"time"

	"example.com/gocount"
)

func main() {
	buf := make([]byte, 1<<24)
	for i := range buf {
		buf[i] = byte(uint32(i) * 2654435761 >> 13)
	}
	start, total := time.Now(), 0
	for r := 0; r < 50; r++ {
		total += gocount.CountByte(buf, byte(r))
	}
	fmt.Printf("%d %.2f GB/s\n", total, 50*float64(len(buf))/time.Since(start).Seconds()/1e9)
}
