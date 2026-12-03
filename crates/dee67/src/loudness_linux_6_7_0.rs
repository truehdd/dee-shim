//! Loudness meter 6.7.0, Linux x86_64.

use crate::{Ident, Kind, Os, Profile, Site};

pub static PROFILE: Profile = Profile {
    tool: "dee_measure_loudness",
    os: Os::Linux,
    version: "6.7.0",
    ident: Ident::GnuBuildId("aff621c10b3420c35cd53481331a9f2f3f90d018"),
    sites: SITES,
};

static SITES: &[Site] = &[
    Site {
        name: "loudness.input.counts",
        va: 0x50B359,
        kind: Kind::Patch {
            new: "c7 44 24 08 08 00 00 00",
        },
        expect: "c7 44 24 08 06 00 00 00",
        note: "Builds the input check's list of channel counts 1, 2, 6: the store of the 6.",
    },
    Site {
        name: "loudness.meter.cases",
        va: 0x1149C08,
        kind: Kind::Data,
        expect: "8c 27 3d ff dc 27 3d ff 98 98 2d ff 98 98 2d ff",
        note: "Meter setup: jump table by channel count from 1, offsets from 4 bytes before.",
    },
    Site {
        name: "loudness.meter.config",
        va: 0x51C060,
        kind: Kind::Patch {
            new: "b8 04 00 00 00",
        },
        expect: "b8 0b 00 00 00",
        note: "Meter setup: the case for 16 channels, a mov of its channel configuration.",
    },
    Site {
        name: "loudness.result.cases",
        va: 0x11462D8,
        kind: Kind::Data,
        expect: "4c fe 38 ff 9c fe 38 ff 77 70 2d ff 77 70 2d ff",
        note: "Result type: jump table by channel count from 1, offsets from 4 bytes before.",
    },
    Site {
        name: "loudness.wav.source_info",
        va: 0x527B80,
        kind: Kind::Hook { steal: 13 },
        expect: "41 57 66 0f ef c0 41 56 41 55 49 89 d5",
        note: "getSourceInfo (result, input, reporter): the inputs' channel counts and rates.",
    },
    Site {
        name: "loudness.wav.source.open",
        va: 0xF052C0,
        kind: Kind::Hook { steal: 13 },
        expect: "41 57 66 0f ef c0 41 56 49 89 d6 41 55",
        note: "WAV file source constructor (this, path, start, end); channel count at +8.",
    },
    Site {
        name: "loudness.wav.source.read",
        va: 0xF05570,
        kind: Kind::Hook { steal: 15 },
        expect: "41 57 41 56 41 55 41 54 49 89 f4 55 48 89 d5",
        note: "WAV file source read (this, float buffers per channel, max frames).",
    },
];
