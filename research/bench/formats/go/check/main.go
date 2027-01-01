// Checks the generated Go code. Prints one JSON object.
//
// It reads messages that Python wrote, writes them again, and makes real calls through the generated call code.
package main

import (
	"bufio"
	"context"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"io"
	"os"
	"reflect"

	"google.golang.org/protobuf/proto"
	"google.golang.org/protobuf/reflect/protoreflect"
	"google.golang.org/protobuf/reflect/protoregistry"

	"vap-formats/call"
	"vap-formats/gen/vap"
	"vap-formats/gen/vapasync"
)

func check(err error) {
	if err != nil {
		panic(err)
	}
}

// A transport in memory, for the test.
type pipe struct {
	in  <-chan []byte
	out chan<- []byte
}

func (p pipe) Send(b []byte) error { p.out <- b; return nil }
func (p pipe) CloseSend() error    { close(p.out); return nil }
func (p pipe) Recv() ([]byte, error) {
	if b, ok := <-p.in; ok {
		return b, nil
	}
	return nil, io.EOF
}

type memory struct{ handlers call.Handlers }

func (m memory) Open(ctx context.Context, method string) (call.Conn, error) {
	h, ok := m.handlers[method]
	if !ok {
		return nil, fmt.Errorf("no %s", method)
	}
	a, b := make(chan []byte, 8), make(chan []byte, 8)
	go func() { check(h(ctx, pipe{a, b})) }()
	return pipe{b, a}, nil
}

// A handler that sells coffee, if someone approves.
type shop struct{ ended string }

func (s *shop) Handle(_ context.Context, c *call.Stream[vap.HandleOut, vap.HandleIn, *vap.HandleOut, *vap.HandleIn]) error {
	if _, err := c.Recv(); err != nil {
		return err
	}
	check(c.Send(&vap.HandleOut{Kind: &vap.HandleOut_Approval{Approval: &vap.Approval{Description: "Buy coffee", Confirmed: true, Identity: vap.Identity_IDENTITY_LIKELY, ValidS: 120}}}))
	r, err := c.Recv()
	if err != nil {
		return err
	}
	end := vap.Outcome_OUTCOME_FAILED
	if r.GetApproved().GetConfirmed() {
		end = vap.Outcome_OUTCOME_DONE
	}
	check(c.Send(&vap.HandleOut{Kind: &vap.HandleOut_End{End: end}}))
	return c.CloseSend()
}

func (s *shop) EndConversation(_ context.Context, r *vap.EndConversationRequest) (*vap.EndConversationResponse, error) {
	s.ended = r.Conversation
	return &vap.EndConversationResponse{}, nil
}

func calls() bool {
	s, ctx := &shop{}, context.Background()
	h := vap.HandlerServiceClient{Transport: memory{vap.HandlerServiceHandlers(s)}}
	c, err := h.Handle(ctx)
	check(err)
	check(c.Send(&vap.HandleIn{Kind: &vap.HandleIn_Start{Start: &vap.HandleStart{Input: &vap.HandleStart_Text{Text: "buy more coffee"}}}}))
	ask, err := c.Recv()
	check(err)
	check(c.Send(&vap.HandleIn{Kind: &vap.HandleIn_Approved{Approved: &vap.Proof{Confirmed: true}}}))
	end, err := c.Recv()
	check(err)
	_, last := c.Recv()
	_, err = h.EndConversation(ctx, &vap.EndConversationRequest{Conversation: "c4"})
	check(err)
	return ask.GetApproval().GetDescription() == "Buy coffee" && end.GetEnd() == vap.Outcome_OUTCOME_DONE && last == io.EOF && s.ended == "c4"
}

func main() {
	types := map[string]func() any{
		"ListenUp": func() any { return &vapasync.ListenUp{} }, "ListenDown": func() any { return &vapasync.ListenDown{} },
		"SpeakDown": func() any { return &vapasync.SpeakDown{} }, "SpeakUp": func() any { return &vapasync.SpeakUp{} },
		"ShowStateRequest": func() any { return &vapasync.ShowStateRequest{} },
		"RecognizeIn":      func() any { return &vapasync.RecognizeIn{} }, "RecognizeOut": func() any { return &vapasync.RecognizeOut{} },
		"SynthesizeIn": func() any { return &vapasync.SynthesizeIn{} }, "SynthesizeOut": func() any { return &vapasync.SynthesizeOut{} },
		"HandleIn": func() any { return &vapasync.HandleIn{} }, "HandleOut": func() any { return &vapasync.HandleOut{} },
		"EndConversationRequest": func() any { return &vapasync.EndConversationRequest{} },
		"AnnounceRequest":        func() any { return &vapasync.AnnounceRequest{} }, "AnnounceResponse": func() any { return &vapasync.AnnounceResponse{} },
		"VerifyIn": func() any { return &vapasync.VerifyIn{} }, "VerifyOut": func() any { return &vapasync.VerifyOut{} },
	}
	f, err := os.Open(os.Args[1])
	check(err)
	total, pb, js, changed := 0, 0, 0, map[string]string{}
	for s := bufio.NewScanner(f); s.Scan(); total++ {
		var x struct {
			Name, Proto string
			Body        json.RawMessage
		}
		check(json.Unmarshal(s.Bytes(), &x))
		wire, err := base64.StdEncoding.DecodeString(x.Proto)
		check(err)
		t, err := protoregistry.GlobalTypes.FindMessageByName(protoreflect.FullName("vap.v1alpha1." + x.Name))
		check(err)
		m := t.New().Interface()
		check(proto.Unmarshal(wire, m))
		// Another language may order the fields differently, so compare what the bytes mean.
		again, err := proto.Marshal(m)
		check(err)
		back := t.New().Interface()
		check(proto.Unmarshal(again, back))
		if len(again) == len(wire) && proto.Equal(m, back) && len(m.ProtoReflect().GetUnknown()) == 0 {
			pb++
		}
		v := types[x.Name]()
		err = json.Unmarshal(x.Body, v)
		out, err2 := json.Marshal(v)
		var before, after any
		check(json.Unmarshal(x.Body, &before))
		if err == nil && err2 == nil && json.Unmarshal(out, &after) == nil && reflect.DeepEqual(before, after) {
			js++
		} else if _, ok := changed[x.Name]; !ok {
			changed[x.Name] = fmt.Sprintf("%s became %s (%v)", x.Body, out, err)
		}
	}
	check(json.NewEncoder(os.Stdout).Encode(map[string]any{"messages": total, "protobuf": pb, "asyncapi": js, "asyncapi changed": changed, "calls work": calls()}))
}
