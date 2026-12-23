# rkms-time
_You probably shouldn't be here._

Even though steps have been taken to make this as efficient as possible, it is 
not a complete date-time crate; it does nothing with offsets but record them, 
and doesn't even implement `Ord`/`PartialOrd` for them correctly. It has taken 
steps to be as fast as possible, but it's probably not as efficient or practical 
as [time](https://docs.rs/time/latest/time/) or 
[jiff](https://docs.rs/jiff/latest/jiff/).

## Why, then?
This crate has been developed for the sole purpose of working with `W3CDTF` and 
`RKMS-ISO8601` dates (primarily for use in DataCite). With the death of 
`chrono`, no other known crate was capable of seamlessly parsing dates partially 
(i.e. from just a year, to a full timestamp with offset). Under the hood, that's 
all this really does, validates and efficiently formats these dates and ranges.

## Features
This crate has zero dependencies for regular usage. Two dependencies can be 
implemented with features:

| feature | activates | for |
|---|---|---|
| `oracle` | [`oracle`](https://crates.io/crates/oracle) | For reading to an writing from `oracle::sql_types::Timestamp` for `RawDateTime`. |
| `serde` | [`serde`](https://crates.io/crates/serde) | For serializing types to a common ISO-8601 format (with default values if only a year is set), and deserializing from a range of possible inputs.  |