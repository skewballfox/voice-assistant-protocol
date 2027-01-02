// Package call carries protobuf calls over any transport. It knows nothing about VAP.
package call

import (
	"context"
	"errors"
	"io"

	"google.golang.org/protobuf/proto"
)

// Conn is one call. Recv returns io.EOF after the other side has called CloseSend.
type Conn interface {
	Send([]byte) error
	Recv() ([]byte, error)
	CloseSend() error
}

// Transport starts calls. CoAP, QUIC and tests each need one of these.
type Transport interface {
	Open(ctx context.Context, method string) (Conn, error)
}

// Handlers maps a method to the code that answers it. A transport's server looks calls up here.
type Handlers map[string]func(context.Context, Conn) error

type message[T any] interface {
	*T
	proto.Message
}

// Stream sends Out and receives In.
type Stream[Out, In any, O message[Out], I message[In]] struct{ Conn Conn }

func (s *Stream[Out, In, O, I]) Send(m O) error {
	b, err := proto.Marshal(m)
	if err != nil {
		return err
	}
	return s.Conn.Send(b)
}

func (s *Stream[Out, In, O, I]) Recv() (I, error) {
	b, err := s.Conn.Recv()
	if err != nil {
		return nil, err
	}
	m := I(new(In))
	return m, proto.Unmarshal(b, m)
}

func (s *Stream[Out, In, O, I]) CloseSend() error { return s.Conn.CloseSend() }

func Open[Out, In any, O message[Out], I message[In]](ctx context.Context, t Transport, method string) (*Stream[Out, In, O, I], error) {
	c, err := t.Open(ctx, method)
	return &Stream[Out, In, O, I]{c}, err
}

func Unary[Out, In any, O message[Out], I message[In]](ctx context.Context, t Transport, method string, m O) (I, error) {
	s, err := Open[Out, In, O, I](ctx, t, method)
	if err != nil {
		return nil, err
	}
	if err := errors.Join(s.Send(m), s.CloseSend()); err != nil {
		return nil, err
	}
	r, err := s.Recv()
	if err == io.EOF {
		return nil, io.ErrUnexpectedEOF
	}
	return r, err
}

func Streaming[Out, In any, O message[Out], I message[In]](f func(context.Context, *Stream[Out, In, O, I]) error) func(context.Context, Conn) error {
	return func(ctx context.Context, c Conn) error { return f(ctx, &Stream[Out, In, O, I]{c}) }
}

func Single[In, Out any, I message[In], O message[Out]](f func(context.Context, I) (O, error)) func(context.Context, Conn) error {
	return func(ctx context.Context, c Conn) error {
		s := &Stream[Out, In, O, I]{c}
		in, err := s.Recv()
		if err != nil {
			return err
		}
		out, err := f(ctx, in)
		if err != nil {
			return err
		}
		return errors.Join(s.Send(out), s.CloseSend())
	}
}
