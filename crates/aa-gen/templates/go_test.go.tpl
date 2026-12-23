package {{package}}

import (
	"bytes"
	"encoding/binary"
	"encoding/hex"
	"fmt"
	"math"
	"os"
	"strconv"
	"strings"
	"testing"
	"time"

	kernel "{{import}}"
)

type aaCase struct {
	s      []uint64
	b      [][]byte
	ret    uint64
	out    [][]byte
	expect bool
}

var aaKinds = []int{ {{kinds}} }

var _ = math.Float32bits
var _ = binary.LittleEndian
var _ = bytes.NewReader

func aaBool(v bool) uint64 {
	if v {
		return 1
	}
	return 0
}

func aaBytes(v any) []byte {
	if b, ok := v.([]byte); ok {
		return append([]byte(nil), b...)
	}
	var buf bytes.Buffer
	binary.Write(&buf, binary.LittleEndian, v)
	return buf.Bytes()
}

func aaToken(t string) []byte {
	if t == "-" {
		return []byte{}
	}
	b, _ := hex.DecodeString(t)
	return b
}

func aaParse(path string) []aaCase {
	raw, err := os.ReadFile(path)
	if err != nil {
		panic(err)
	}
	var cs []aaCase
	for _, line := range strings.Split(string(raw), "\n") {
		f := strings.Fields(line)
		if len(f) == 0 {
			continue
		}
		switch f[0] {
		case "C":
			c := aaCase{s: make([]uint64, {{nparams}}), b: make([][]byte, {{nparams}})}
			for i, k := range aaKinds {
				if k == 0 {
					c.s[i], _ = strconv.ParseUint(f[i+1], 16, 64)
				} else {
					c.b[i] = aaToken(f[i+1])
					c.s[i] = uint64(len(c.b[i]))
				}
			}
			cs = append(cs, c)
		case "E":
			c := &cs[len(cs)-1]
			c.ret, _ = strconv.ParseUint(strings.Replace(f[1], "-", "0", 1), 16, 64)
			c.out = make([][]byte, {{nparams}})
			j := 2
			for i, k := range aaKinds {
				if k == 2 {
					c.out[i] = aaToken(f[j])
					j++
				}
			}
			c.expect = true
		}
	}
	return cs
}

func aaInvoke(fn {{sig}}, c *aaCase) (uint64, [][]byte) {
	{{decode}}
	{{call}}
	outs := make([][]byte, {{nparams}})
	{{encode}}
	return {{retbits}}, outs
}

func aaBind(c *aaCase) func(fn {{sig}}) uint64 {
	{{decode}}
	return func(fn {{sig}}) uint64 {
		{{call}}
		return {{retbits}}
	}
}

var aaSink uint64

func aaSame(a, b uint64, ao, bo [][]byte) bool {
	if {{hasret}} && a != b {
		return false
	}
	for i := range ao {
		if aaKinds[i] == 2 && !bytes.Equal(ao[i], bo[i]) {
			return false
		}
	}
	return true
}

func aaHex(b []byte) string {
	if len(b) == 0 {
		return "-"
	}
	return hex.EncodeToString(b)
}

func TestAsmAnything{{unit}}(t *testing.T) {
	path := os.Getenv("AA_CASES")
	if path == "" {
		t.Skip("set AA_CASES")
	}
	kernel.Impl = nil
	cs := aaParse(path)
	switch os.Getenv("AA_MODE") {
	case "record":
		for i := range cs {
			r, outs := aaInvoke({{function}}, &cs[i])
			line := "E " + strconv.FormatUint(r, 16)
			if !{{hasret}} {
				line = "E -"
			}
			for k, o := range outs {
				if aaKinds[k] == 2 {
					line += " " + aaHex(o)
				}
			}
			fmt.Println(line)
		}
	case "bench":
		ms, _ := strconv.ParseFloat(os.Getenv("AA_MS"), 64)
		all := append([]kernel.Variant{ {Name: "ref", Available: true, Fn: {{function}}} }, kernel.Variants...)
		bound := make([]func(fn {{sig}}) uint64, len(cs))
		for i := range cs {
			bound[i] = aaBind(&cs[i])
		}
		for _, v := range all {
			if !v.Available {
				fmt.Println("SKIP", v.Name, "cpu")
				continue
			}
			best, sweeps := math.MaxFloat64, 0
			for rep := 0; rep < 5; rep++ {
				start, n := time.Now(), 0
				for time.Since(start).Seconds()*1000 < ms/5 {
					for _, call := range bound {
						aaSink += call(v.Fn)
					}
					n++
				}
				best = math.Min(best, float64(time.Since(start).Nanoseconds())/float64(n))
				sweeps += n
			}
			fmt.Printf("BENCH %s %.1f %d\n", v.Name, best, sweeps)
		}
	default:
		live := os.Getenv("AA_MODE") == "live"
		for _, v := range kernel.Variants {
			if !v.Available {
				fmt.Println("SKIP", v.Name, "cpu")
				continue
			}
			ok := 0
			for i := range cs {
				want, wantOut := cs[i].ret, cs[i].out
				if live {
					want, wantOut = aaInvoke({{function}}, &cs[i])
				}
				got, gotOut := aaInvoke(v.Fn, &cs[i])
				if aaSame(want, got, wantOut, gotOut) {
					ok++
				} else {
					fmt.Printf("FAIL %d %s ret want=%x got=%x\n", i, v.Name, want, got)
				}
			}
			fmt.Printf("PASS %s %d %d\n", v.Name, ok, len(cs))
		}
	}
}
