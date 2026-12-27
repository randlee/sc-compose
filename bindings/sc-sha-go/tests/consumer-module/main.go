package main

import (
	"fmt"

	scsha "github.com/randlee/sc-compose/bindings/sc-sha-go/go/sc_sha_go"
)

func main() {
	hash, err := scsha.CalculateHash([]byte("hello\r\n"))
	if err != nil {
		panic(err)
	}
	if hash.Sha256 != "5891b5b522d5df086d0ff0b110fbd9d21bb4fc7163af34d08286a2e846f6be03" {
		panic(fmt.Sprintf("unexpected normalized hash: %s", hash.Sha256))
	}
	fmt.Println(hash.Sha256)

	total := scsha.EmptySetTotal()
	for _, item := range []string{
		"f6203c1ee32b5072c4607f101df9cd45affcd37dcc16bcd4154884cc48b1ec85",
		"d95630fc992ab9ba77c6aae5ac2ba902aab492fcabdd2ce8dd0ff955952b97c1",
		"9c308f80b44aacefb60f9c8eae50ea6db2ca7110caaff273a65629e86a8a2d76",
		"a5e7846d28c7ea92f399eae1bd1dd23c61184e0f1eccf7a3bcb7d35fb537d055",
		"aaa3680682d5a991fa330bb932c3c01f118d98c6b818d3fd694d83bf3feefae5",
	} {
		total, err = scsha.AddToSetTotal(total, item)
		if err != nil {
			panic(err)
		}
	}
	set, err := scsha.CalculateSetHash([][]byte{[]byte("v1"), []byte("collection")}, total)
	if err != nil {
		panic(err)
	}
	if set.Sha256 != "51e454ec09dac22348c3115269738abc0fb21574694c75fbee26a30275ed6aa1" {
		panic(fmt.Sprintf("unexpected set hash: %s", set.Sha256))
	}
	fmt.Println(set.Sha256)
}
