#[cfg(not(feature = "std"))]
use alloc::string::{FromUtf8Error, String, ToString};
use core::fmt;
use core::pin::Pin;
use core::time::Duration;
#[cfg(feature = "std")]
use std::string::FromUtf8Error;

use futures_core::stream::Stream;
use futures_core::task::{Context, Poll};
use nom::error::Error as NomError;
use pin_project_lite::pin_project;

use crate::event::Event;
use crate::parser::{RawEventLine, is_bom, is_lf, line};
use crate::utf8_stream::{Utf8Stream, Utf8StreamError};

/// Largest size in bytes of a single event. A provider can send a whole
/// response in one event, so the limit is far above any usual event.
const MAX_EVENT_SIZE: usize = 32 * 1024 * 1024;

#[derive(Default, Debug)]
struct EventBuilder {
    event: Event,
    is_complete: bool,
}

impl EventBuilder {
    /// From the HTML spec
    ///
    /// -> If the field name is "event"
    ///    Set the event type buffer to field value.
    ///
    /// -> If the field name is "data"
    ///    Append the field value to the data buffer, then append a single
    /// U+000A LINE FEED (LF)    character to the data buffer.
    ///
    /// -> If the field name is "id"
    ///    If the field value does not contain U+0000 NULL, then set the last
    /// event ID buffer    to the field value. Otherwise, ignore the field.
    ///
    /// -> If the field name is "retry"
    ///    If the field value consists of only ASCII digits, then interpret the
    /// field value as    an integer in base ten, and set the event stream's
    /// reconnection time to that integer.    Otherwise, ignore the field.
    ///
    /// -> Otherwise
    ///    The field is ignored.
    fn add(&mut self, line: RawEventLine) {
        match line {
            RawEventLine::Field(field, val) => {
                let val = val.unwrap_or("");
                match field {
                    "event" => {
                        self.event.event = val.to_string();
                    }
                    "data" => {
                        self.event.data.push_str(val);
                        self.event.data.push('\u{000A}');
                    }
                    "id" if !val.contains('\u{0000}') => self.event.id = val.to_string(),
                    "retry" => {
                        if let Ok(val) = val.parse::<u64>() {
                            self.event.retry = Some(Duration::from_millis(val))
                        }
                    }
                    _ => {}
                }
            }
            RawEventLine::Comment(_) => {}
            RawEventLine::Empty => self.is_complete = true,
        }
    }

    /// From the HTML spec
    ///
    /// 1. Set the last event ID string of the event source to the value of the
    ///    last event ID buffer. The buffer does not get reset, so the last
    ///    event ID string of the event source remains set to this value until
    ///    the next time it is set by the server.
    /// 2. If the data buffer is an empty string, set the data buffer and the
    ///    event type buffer to the empty string and return.
    /// 3. If the data buffer's last character is a U+000A LINE FEED (LF)
    ///    character, then remove the last character from the data buffer.
    /// 4. Let event be the result of creating an event using MessageEvent, in
    ///    the relevant Realm of the EventSource object.
    /// 5. Initialize event's type attribute to message, its data attribute to
    ///    data, its origin attribute to the serialization of the origin of the
    ///    event stream's final URL (i.e., the URL after redirects), and its
    ///    lastEventId attribute to the last event ID string of the event
    ///    source.
    /// 6. If the event type buffer has a value other than the empty string,
    ///    change the type of the newly created event to equal the value of the
    ///    event type buffer.
    /// 7. Set the data buffer and the event type buffer to the empty string.
    /// 8. Queue a task which, if the readyState attribute is set to a value
    ///    other than CLOSED, dispatches the newly created event at the
    ///    EventSource object.
    fn dispatch(&mut self) -> Option<Event> {
        let builder = core::mem::take(self);
        let mut event = builder.event;
        self.event.id = event.id.clone();

        if event.data.is_empty() {
            return None;
        }

        if is_lf(event.data.chars().next_back().unwrap()) {
            event.data.pop();
        }

        if event.event.is_empty() {
            event.event = "message".to_string();
        }

        Some(event)
    }
}

#[derive(Debug, Clone, Copy)]
pub enum EventStreamState {
    NotStarted,
    Started,
    Terminated,
}

impl EventStreamState {
    fn is_terminated(self) -> bool {
        matches!(self, Self::Terminated)
    }
    fn is_started(self) -> bool {
        matches!(self, Self::Started)
    }
}

pin_project! {
/// A Stream of events
pub struct EventStream<S> {
    #[pin]
    stream: Utf8Stream<S>,
    buffer: String,
    // Whether `buffer` may hold a complete line. Without it, every chunk of a
    // long line would parse the line from its start again.
    has_line: bool,
    max_event_size: usize,
    builder: EventBuilder,
    state: EventStreamState,
    last_event_id: String,
}
}

impl<S> EventStream<S> {
    /// Initialize the EventStream with a Stream
    pub fn new(stream: S) -> Self {
        Self {
            stream: Utf8Stream::new(stream),
            buffer: String::new(),
            has_line: false,
            max_event_size: MAX_EVENT_SIZE,
            builder: EventBuilder::default(),
            state: EventStreamState::NotStarted,
            last_event_id: String::new(),
        }
    }

    /// Set the last event ID of the stream. Useful for initializing the stream
    /// with a previous last event ID
    pub fn set_last_event_id(&mut self, id: impl Into<String>) {
        self.last_event_id = id.into();
    }

    /// Get the last event ID of the stream
    pub fn last_event_id(&self) -> &str {
        &self.last_event_id
    }

    #[cfg(test)]
    fn max_event_size(mut self, size: usize) -> Self {
        self.max_event_size = size;
        self
    }
}

/// Error thrown while parsing an event line
#[derive(Debug, PartialEq)]
pub enum EventStreamError<E> {
    /// Source stream is not valid UTF8
    Utf8(FromUtf8Error),
    /// Source stream is not a valid EventStream
    Parser(NomError<String>),
    /// A single event is larger than the limit in bytes. The stream ends after
    /// this error.
    EventTooLarge(usize),
    /// Underlying source stream error
    Transport(E),
}

impl<E> From<Utf8StreamError<E>> for EventStreamError<E> {
    fn from(err: Utf8StreamError<E>) -> Self {
        match err {
            Utf8StreamError::Utf8(err) => Self::Utf8(err),
            Utf8StreamError::Transport(err) => Self::Transport(err),
        }
    }
}

impl<E> From<NomError<&str>> for EventStreamError<E> {
    fn from(err: NomError<&str>) -> Self {
        EventStreamError::Parser(NomError::new(err.input.to_string(), err.code))
    }
}

impl<E> fmt::Display for EventStreamError<E>
where
    E: fmt::Display,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Utf8(err) => f.write_fmt(format_args!("UTF8 error: {}", err)),
            Self::Parser(err) => f.write_fmt(format_args!("Parse error: {}", err)),
            Self::EventTooLarge(limit) => f.write_fmt(format_args!(
                "Event is larger than the limit of {limit} bytes"
            )),
            Self::Transport(err) => f.write_fmt(format_args!("Transport error: {}", err)),
        }
    }
}

#[cfg(feature = "std")]
impl<E> std::error::Error for EventStreamError<E> where E: fmt::Display + fmt::Debug + Send + Sync {}

fn parse_event<E>(
    buffer: &mut String,
    builder: &mut EventBuilder,
) -> Result<Option<Event>, EventStreamError<E>> {
    if buffer.is_empty() {
        return Ok(None);
    }
    loop {
        match line(buffer.as_ref()) {
            Ok((rem, next_line)) => {
                builder.add(next_line);
                let consumed = buffer.len() - rem.len();
                let rem = buffer.split_off(consumed);
                *buffer = rem;
                if builder.is_complete
                    && let Some(event) = builder.dispatch()
                {
                    return Ok(Some(event));
                }
            }
            Err(nom::Err::Incomplete(_)) => return Ok(None),
            Err(nom::Err::Error(err)) | Err(nom::Err::Failure(err)) => return Err(err.into()),
        }
    }
}

impl<S, B, E> Stream for EventStream<S>
where
    S: Stream<Item = Result<B, E>>,
    B: AsRef<[u8]>,
{
    type Item = Result<Event, EventStreamError<E>>;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context) -> Poll<Option<Self::Item>> {
        let mut this = self.project();

        if *this.has_line {
            match parse_event(this.buffer, this.builder) {
                Ok(Some(event)) => {
                    *this.last_event_id = event.id.clone();
                    return Poll::Ready(Some(Ok(event)));
                }
                Err(err) => return Poll::Ready(Some(Err(err))),
                Ok(None) => *this.has_line = false,
            }
        }

        if this.state.is_terminated() {
            return Poll::Ready(None);
        }

        loop {
            match this.stream.as_mut().poll_next(cx) {
                Poll::Ready(Some(Ok(string))) => {
                    if string.is_empty() {
                        continue;
                    }

                    let slice = if this.state.is_started() {
                        string.as_str()
                    } else {
                        *this.state = EventStreamState::Started;
                        string.strip_prefix(is_bom).unwrap_or(&string)
                    };
                    // A CR at the end of the buffer waits for the next chunk,
                    // which shows whether an LF belongs to it.
                    *this.has_line = this.buffer.ends_with('\r') || slice.contains(['\r', '\n']);
                    this.buffer.push_str(slice);

                    if *this.has_line {
                        match parse_event(this.buffer, this.builder) {
                            Ok(Some(event)) => {
                                *this.last_event_id = event.id.clone();
                                return Poll::Ready(Some(Ok(event)));
                            }
                            Err(err) => return Poll::Ready(Some(Err(err))),
                            Ok(None) => *this.has_line = false,
                        }
                    }

                    // Both parts of the unfinished event count: its complete
                    // `data` lines and the line that is still open.
                    if this.buffer.len() + this.builder.event.data.len() > *this.max_event_size {
                        *this.buffer = String::new();
                        *this.builder = EventBuilder::default();
                        *this.state = EventStreamState::Terminated;
                        return Poll::Ready(Some(Err(EventStreamError::EventTooLarge(
                            *this.max_event_size,
                        ))));
                    }
                }
                Poll::Ready(Some(Err(err))) => return Poll::Ready(Some(Err(err.into()))),
                Poll::Ready(None) => {
                    *this.state = EventStreamState::Terminated;
                    return Poll::Ready(None);
                }
                Poll::Pending => return Poll::Pending,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use futures::prelude::*;
    use pretty_assertions::assert_eq;

    use super::*;

    #[tokio::test]
    async fn valid_data_fields() {
        assert_eq!(
            EventStream::new(futures::stream::iter(vec![Ok::<_, ()>(
                "data: Hello, world!\n\n"
            )]))
            .try_collect::<Vec<_>>()
            .await
            .unwrap(),
            vec![Event {
                event: "message".to_string(),
                data: "Hello, world!".to_string(),
                ..Default::default()
            }]
        );
        assert_eq!(
            EventStream::new(futures::stream::iter(vec![
                Ok::<_, ()>("data: Hello,"),
                Ok::<_, ()>(" world!\n\n")
            ]))
            .try_collect::<Vec<_>>()
            .await
            .unwrap(),
            vec![Event {
                event: "message".to_string(),
                data: "Hello, world!".to_string(),
                ..Default::default()
            }]
        );
        assert_eq!(
            EventStream::new(futures::stream::iter(vec![
                Ok::<_, ()>("data: Hello,"),
                Ok::<_, ()>(""),
                Ok::<_, ()>(" world!\n\n")
            ]))
            .try_collect::<Vec<_>>()
            .await
            .unwrap(),
            vec![Event {
                event: "message".to_string(),
                data: "Hello, world!".to_string(),
                ..Default::default()
            }]
        );
        assert_eq!(
            EventStream::new(futures::stream::iter(vec![Ok::<_, ()>(
                "data: Hello, world!\n"
            )]))
            .try_collect::<Vec<_>>()
            .await
            .unwrap(),
            vec![]
        );
        assert_eq!(
            EventStream::new(futures::stream::iter(vec![Ok::<_, ()>(
                "data: Hello,\ndata: world!\n\n"
            )]))
            .try_collect::<Vec<_>>()
            .await
            .unwrap(),
            vec![Event {
                event: "message".to_string(),
                data: "Hello,\nworld!".to_string(),
                ..Default::default()
            }]
        );
        assert_eq!(
            EventStream::new(futures::stream::iter(vec![Ok::<_, ()>(
                "data: Hello,\n\ndata: world!\n\n"
            )]))
            .try_collect::<Vec<_>>()
            .await
            .unwrap(),
            vec![
                Event {
                    event: "message".to_string(),
                    data: "Hello,".to_string(),
                    ..Default::default()
                },
                Event {
                    event: "message".to_string(),
                    data: "world!".to_string(),
                    ..Default::default()
                }
            ]
        );
    }

    #[tokio::test]
    async fn spec_examples() {
        assert_eq!(
            EventStream::new(futures::stream::iter(vec![Ok::<_, ()>(
                "data: This is the first message.

data: This is the second message, it
data: has two lines.

data: This is the third message.

"
            )]))
            .try_collect::<Vec<_>>()
            .await
            .unwrap(),
            vec![
                Event {
                    event: "message".to_string(),
                    data: "This is the first message.".to_string(),
                    ..Default::default()
                },
                Event {
                    event: "message".to_string(),
                    data: "This is the second message, it\nhas two lines.".to_string(),
                    ..Default::default()
                },
                Event {
                    event: "message".to_string(),
                    data: "This is the third message.".to_string(),
                    ..Default::default()
                }
            ]
        );
        assert_eq!(
            EventStream::new(futures::stream::iter(vec![Ok::<_, ()>(
                "event: add
data: 73857293

event: remove
data: 2153

event: add
data: 113411

"
            )]))
            .try_collect::<Vec<_>>()
            .await
            .unwrap(),
            vec![
                Event {
                    event: "add".to_string(),
                    data: "73857293".to_string(),
                    ..Default::default()
                },
                Event {
                    event: "remove".to_string(),
                    data: "2153".to_string(),
                    ..Default::default()
                },
                Event {
                    event: "add".to_string(),
                    data: "113411".to_string(),
                    ..Default::default()
                }
            ]
        );
        assert_eq!(
            EventStream::new(futures::stream::iter(vec![Ok::<_, ()>(
                "data: YHOO
data: +2
data: 10

"
            )]))
            .try_collect::<Vec<_>>()
            .await
            .unwrap(),
            vec![Event {
                event: "message".to_string(),
                data: "YHOO\n+2\n10".to_string(),
                ..Default::default()
            },]
        );
        assert_eq!(
            EventStream::new(futures::stream::iter(vec![Ok::<_, ()>(
                ": test stream

data: first event
id: 1

data:second event
id

data:  third event

"
            )]))
            .try_collect::<Vec<_>>()
            .await
            .unwrap(),
            vec![
                Event {
                    event: "message".to_string(),
                    id: "1".to_string(),
                    data: "first event".to_string(),
                    ..Default::default()
                },
                Event {
                    event: "message".to_string(),
                    data: "second event".to_string(),
                    ..Default::default()
                },
                Event {
                    event: "message".to_string(),
                    data: " third event".to_string(),
                    ..Default::default()
                }
            ]
        );
        assert_eq!(
            EventStream::new(futures::stream::iter(vec![Ok::<_, ()>(
                "data

data
data

data:
"
            )]))
            .try_collect::<Vec<_>>()
            .await
            .unwrap(),
            vec![
                Event {
                    event: "message".to_string(),
                    data: "".to_string(),
                    ..Default::default()
                },
                Event {
                    event: "message".to_string(),
                    data: "\n".to_string(),
                    ..Default::default()
                },
            ]
        );
        assert_eq!(
            EventStream::new(futures::stream::iter(vec![Ok::<_, ()>(
                "data:test

data: test

"
            )]))
            .try_collect::<Vec<_>>()
            .await
            .unwrap(),
            vec![
                Event {
                    event: "message".to_string(),
                    data: "test".to_string(),
                    ..Default::default()
                },
                Event {
                    event: "message".to_string(),
                    data: "test".to_string(),
                    ..Default::default()
                },
            ]
        );
    }

    fn message(data: &str) -> Event {
        Event {
            event: "message".to_string(),
            data: data.to_string(),
            ..Default::default()
        }
    }

    async fn collect(
        chunks: Vec<&'static str>,
        max_event_size: usize,
    ) -> Vec<Result<Event, EventStreamError<()>>> {
        EventStream::new(futures::stream::iter(chunks).map(Ok::<_, ()>))
            .max_event_size(max_event_size)
            .collect()
            .await
    }

    #[tokio::test]
    async fn line_without_end_over_the_limit_ends_the_stream() {
        let fixture = vec!["data: ", "12345678", "12345678", "\n\ndata: next\n\n"];

        let actual = collect(fixture, 16).await;

        let expected = vec![Err(EventStreamError::EventTooLarge(16))];
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn data_lines_without_event_end_over_the_limit_end_the_stream() {
        let fixture = vec!["data: 1234567\n", "data: 1234567\n", "data: 1\n", "\n"];

        let actual = collect(fixture, 16).await;

        let expected = vec![Err(EventStreamError::EventTooLarge(16))];
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn small_events_are_not_added_up_for_the_limit() {
        let fixture = vec!["data: 1234567\n\ndata: 1234567\n\n"; 10];

        let actual = collect(fixture, 16).await;

        let expected = (0..20).map(|_| Ok(message("1234567"))).collect::<Vec<_>>();
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn line_ends_split_across_chunks() {
        let fixture = vec![
            "data: a\r",
            "\n\r",
            "\ndata",
            ": b",
            "\r",
            "data: c",
            "\r",
            "\r",
            "data: d\n",
            "\n",
        ];

        let actual = collect(fixture, 1024).await;

        let expected = vec![Ok(message("a")), Ok(message("b\nc")), Ok(message("d"))];
        assert_eq!(actual, expected);
    }
}
