// SPDX-FileCopyrightText: Remade With Rust
//
// SPDX-License-Identifier: LicenseRef-StarCitizen-Developer-Terms

//! The codec of the generated client: prost's own, but it decodes from a plain slice when the message lies in one
//! piece. A telemetry frame nearly always does. Reading through the general `Buf` interface repeats its bookkeeping
//! for every small field and takes about twice the instructions.

use std::marker::PhantomData;

use prost::bytes::Buf;
use prost::Message;
use tonic::codec::{BufferSettings, Codec, DecodeBuf, Decoder};
use tonic::Status;
use tonic_prost::ProstEncoder;

/// Encodes `T` and decodes `U`.
#[derive(Debug, Clone)]
pub struct SliceCodec<T, U>(PhantomData<(T, U)>);

impl<T, U> Default for SliceCodec<T, U> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<T, U> Codec for SliceCodec<T, U>
where
    T: Message + Send + 'static,
    U: Message + Default + Send + 'static,
{
    type Encode = T;
    type Decode = U;
    type Encoder = ProstEncoder<T>;
    type Decoder = SliceDecoder<U>;

    fn encoder(&mut self) -> Self::Encoder {
        ProstEncoder::new(BufferSettings::default())
    }

    fn decoder(&mut self) -> Self::Decoder {
        SliceDecoder(PhantomData)
    }
}

/// Decodes `U`.
#[derive(Debug, Clone)]
pub struct SliceDecoder<U>(PhantomData<U>);

impl<U: Message + Default> Decoder for SliceDecoder<U> {
    type Item = U;
    type Error = Status;

    fn decode(&mut self, buf: &mut DecodeBuf<'_>) -> Result<Option<U>, Status> {
        decode_message(buf).map(Some)
    }
}

/// Reads one message and leaves `buf` empty, also after an error. The error is the one that tonic's codec gives.
fn decode_message<U: Message + Default>(buf: &mut impl Buf) -> Result<U, Status> {
    let len = buf.remaining();
    let item = if buf.chunk().len() == len {
        let item = U::decode(buf.chunk());
        buf.advance(len);
        item
    } else {
        U::decode(buf)
    };
    item.map_err(|e| Status::internal(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v1::{ActorFrame, ActorState, FrameHeader, TelemetryStreamResponse};

    fn frame() -> TelemetryStreamResponse {
        TelemetryStreamResponse {
            header: Some(FrameHeader {
                sequence: 7,
                ..Default::default()
            }),
            actor: Some(ActorFrame {
                state: Some(ActorState {
                    player_name: "Tester".to_owned(),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn one_piece_and_two_pieces_give_the_same_message() {
        let bytes = frame().encode_to_vec();
        for cut in 0..=bytes.len() {
            let mut buf = bytes[..cut].chain(&bytes[cut..]);
            assert_eq!(
                decode_message::<TelemetryStreamResponse>(&mut buf).unwrap(),
                frame()
            );
            assert_eq!(buf.remaining(), 0);
        }
    }

    #[test]
    fn a_broken_message_gives_the_error_of_tonics_codec() {
        let bytes = frame().encode_to_vec();
        for len in 0..bytes.len() {
            let mut slice = &bytes[..len];
            let ours = decode_message::<TelemetryStreamResponse>(&mut slice);
            assert!(slice.is_empty());
            let theirs = TelemetryStreamResponse::decode(&bytes[..len]);
            match (ours, theirs) {
                (Ok(a), Ok(b)) => assert_eq!(a, b),
                (Err(a), Err(b)) => {
                    assert_eq!(a.code(), tonic::Code::Internal);
                    assert_eq!(a.message(), b.to_string());
                }
                (a, b) => panic!("at {len} bytes: {a:?} and {b:?}"),
            }
        }
    }
}
