package {{package}}

type Variant struct {
	Name      string
	Available bool
	Fn        {{sig}}
}

var Impl {{sig}}

func init() {
	for _, v := range Variants {
		if v.Available {
			Impl = v.Fn
			return
		}
	}
}
