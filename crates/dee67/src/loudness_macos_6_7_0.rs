//! Loudness meter 6.7.0, macOS x86_64.

use crate::{Ident, Kind, Os, Profile, Site};

pub static PROFILE: Profile = Profile {
    tool: "dee_measure_loudness",
    os: Os::Macos,
    version: "6.7.0",
    ident: Ident::MachoUuid("19E96BBC-08AB-3501-85E0-666E553761A1"),
    sites: SITES,
};

static SITES: &[Site] = &[
    Site {
        name: "loudness.input.counts",
        va: 0x1000D7219,
        kind: Kind::Patch {
            new: "c7 40 08 08 00 00 00",
        },
        expect: "c7 40 08 06 00 00 00",
        note: "Builds the input check's list of channel counts 1, 2, 6: the store of the 6.",
    },
    Site {
        name: "loudness.meter.counts",
        va: 0x1000DBB52,
        kind: Kind::Patch {
            new: "ba bf 8a 00 00",
        },
        expect: "ba a3 8a 00 00",
        note: "Meter setup: mask of the channel counts, bit count-1.",
    },
    Site {
        name: "loudness.meter.configs",
        va: 0x1008C38B8,
        kind: Kind::Data,
        expect: "00 00 00 00 01 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 07 00 00 00",
        note: "Meter setup: channel configuration by channel count from 1, 16 ints.",
    },
    Site {
        name: "loudness.result.counts",
        va: 0x10007BC87,
        kind: Kind::Patch {
            new: "b9 bf 8a 00 00",
        },
        expect: "b9 a3 8a 00 00",
        note: "Result type: mask of the channel counts, bit count-1.",
    },
    Site {
        name: "loudness.result.types",
        va: 0x1008C1588,
        kind: Kind::Data,
        expect: "00 00 00 00 01 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 02 00 00 00",
        note: "Result type by channel count from 1, 16 ints.",
    },
    Site {
        name: "loudness.wav.source_info",
        va: 0x1000E4310,
        kind: Kind::Hook { steal: 13 },
        expect: "55 48 89 e5 41 57 41 56 53 48 83 ec 28",
        note: "getSourceInfo (result, input, reporter): the inputs' channel counts and rates.",
    },
    Site {
        name: "loudness.wav.source.open",
        va: 0x100088E20,
        kind: Kind::Hook { steal: 17 },
        expect: "55 48 89 e5 41 57 41 56 41 55 41 54 53 48 83 ec 58",
        note: "WAV file source constructor (this, path, start, end); channel count at +8.",
    },
    Site {
        name: "loudness.wav.source.read",
        va: 0x100089310,
        kind: Kind::Hook { steal: 13 },
        expect: "55 48 89 e5 41 57 41 56 53 48 83 ec 28",
        note: "WAV file source read (this, float buffers per channel, max frames).",
    },
];
