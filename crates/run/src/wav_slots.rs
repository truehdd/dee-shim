//! WAV inputs that hold only their layout's channels, in DEE's order or in Microsoft order: the
//! DTHD_WAV_SLOTS, DDP_WAV_SLOTS and LOUDNESS_WAV_SLOTS levers.

use dshim_levers::{wav_format, PcmSlots, WavSlots};
use dshim_profiles::dthd_layouts::{self, Tier};

/// The speakers in Microsoft order, the order of a WAVE_FORMAT_EXTENSIBLE channel mask.
const MICROSOFT: [&str; 14] = [
    "L", "R", "C", "LFE", "Lrs", "Rrs", "Lc", "Rc", "Cs", "S", "Ls", "Rs", "Lvh", "Rvh",
];

/// The slots a layout names, in the order the input holds their channels: DEE's, or with
/// `microsoft` that of [`MICROSOFT`]. A speaker without a place there keeps its place after
/// the others.
fn named<'a>(labels: impl Iterator<Item = Option<&'a str>>, microsoft: bool) -> Vec<usize> {
    let mut named: Vec<(usize, &str)> = labels
        .enumerate()
        .filter_map(|(slot, label)| Some((slot, label?)))
        .collect();
    if microsoft {
        let place = |label: &str| MICROSOFT.iter().position(|m| *m == label);
        named.sort_by_key(|(_, label)| place(label).unwrap_or(MICROSOFT.len()));
    }
    named.into_iter().map(|(slot, _)| slot).collect()
}

/// One input of the tool: what the messages call it, its files, how many input slots it has
/// and which of them its layout names, in the input's channel order.
struct Input {
    name: String,
    files: Vec<String>,
    list: bool,
    total: usize,
    named: Vec<usize>,
}

/// The inputs given with only their layout's channels (--unpadded, --microsoft-order). Every
/// other input must fit its slots, since DEE's own count check is then open.
fn unpadded(inputs: &[Input]) -> Result<Vec<WavSlots>, String> {
    let mut found: Vec<WavSlots> = Vec::new();
    // The inputs read as they are: (channels, file).
    let mut plain: Vec<(usize, &str)> = Vec::new();
    let mut other = None;
    for input in inputs {
        let count = if input.list {
            input.files.len()
        } else {
            match input.files.first().and_then(|path| wav_format(path)) {
                Some((channels, _)) => channels as usize,
                None => continue,
            }
        };
        let reordered = !input.named.windows(2).all(|pair| pair[0] < pair[1]);
        if count == input.total && !reordered {
            if !input.list {
                plain.push((count, &input.files[0]));
            }
            continue;
        }
        if !input.list && count == input.named.len() {
            let same = |w: &&WavSlots| w.slots.len() == count && w.total != input.total;
            if let Some(w) = found.iter().find(same) {
                return Err(format!(
                    "{} and {} both have {count} channels for different presentations; pad one \
                     of them to its presentation's channels",
                    w.path, input.files[0]
                ));
            }
            found.push(WavSlots {
                total: input.total,
                slots: input.named.clone(),
                path: input.files[0].clone(),
            });
        } else {
            other.get_or_insert((input, count));
        }
    }
    // The reader tells two inputs apart by their channel count when DEE spells a path its own
    // way.
    for w in &found {
        if let Some((count, file)) = plain.iter().find(|(count, _)| *count == w.slots.len()) {
            return Err(format!(
                "{} and {file} both have {count} channels for different presentations; give \
                 {} one channel per input slot",
                w.path, w.path
            ));
        }
    }
    match other {
        Some((input, count)) if input.named.windows(2).any(|pair| pair[0] > pair[1]) => {
            Err(format!(
                "{} has {count} channels; in Microsoft order it takes {} (the layout's channels)",
                input.name,
                input.named.len()
            ))
        }
        Some((input, count)) => Err(format!(
            "{} has {count} channels; it takes {} (one per input slot){}",
            input.name,
            input.total,
            if input.list || input.named.len() == input.total {
                String::new()
            } else {
                format!(" or {} (the layout's channels in order)", input.named.len())
            }
        )),
        None => Ok(found),
    }
}

fn option<'a>(argument: &'a str, next: Option<&'a String>, names: &[&str]) -> Option<&'a str> {
    names.iter().find_map(|name| {
        if argument == *name {
            next.map(String::as_str)
        } else if name.starts_with("--") {
            argument.strip_prefix(name)?.strip_prefix('=')
        } else {
            None
        }
    })
}

/// An output given as `named_pipe://`.
pub fn output_pipe(native: &[String]) -> bool {
    native.iter().enumerate().any(|(index, argument)| {
        option(argument, native.get(index + 1), &["-o", "--output"])
            .is_some_and(|output| output.starts_with("named_pipe://"))
    })
}

/// dee_dthd_encoder: each `--presentation` with its format and input, and the layouts given.
/// With `microsoft` a WAV holds its channels in Microsoft order; a wav_list is taken as it is.
pub fn dthd(native: &[String], layouts: &str, microsoft: bool) -> Result<Vec<WavSlots>, String> {
    let layouts = dthd_layouts::parse(layouts).unwrap_or_default();
    let mut found: Vec<(Option<Tier>, Option<&str>, Option<&str>)> = Vec::new();
    let mut atmos = false;
    for (index, argument) in native.iter().enumerate() {
        let next = native.get(index + 1);
        if let Some(value) = option(argument, next, &["--presentation"]) {
            let kind = value.split(':').next().unwrap_or(value);
            atmos |= kind == "atmos";
            found.push((Tier::parse(kind), None, None));
        } else if let Some(last) = found.last_mut() {
            if let Some(value) = option(argument, next, &["-f", "--input-format"]) {
                last.1 = Some(value);
            } else if let Some(value) = option(argument, next, &["-i", "--input"]) {
                last.2 = Some(value);
            }
        }
    }
    let top = found.iter().filter_map(|p| p.0).max_by_key(|t| t.slots());
    let mut inputs = Vec::new();
    for (tier, format, input) in found {
        let (Some(tier), Some(format), Some(input)) = (tier, format, input) else {
            continue;
        };
        if format != "wav" && format != "wav_list" {
            continue;
        }
        let layout = layouts
            .iter()
            .find(|(t, _)| *t == Some(tier) || (t.is_none() && !atmos && top == Some(tier)));
        let total = tier.slots();
        let list = format == "wav_list";
        let named = match layout {
            Some((_, spec)) => named(
                dthd_layouts::slots(spec, total)?.into_iter(),
                microsoft && !list,
            ),
            None => (0..total).collect(),
        };
        inputs.push(Input {
            name: format!("the {} input", tier.name()),
            files: if list {
                crate::paths::split_list(input)
                    .into_iter()
                    .map(str::to_owned)
                    .collect()
            } else {
                vec![input.to_owned()]
            },
            list,
            total,
            named,
        });
    }
    unpadded(&inputs)
}

/// dee_ddp_encoder: the one WAV input, with the layout's input slots (`L R C - S -`). With
/// `microsoft` the WAV holds its channels in Microsoft order, and another format is refused.
pub fn ddp(native: &[String], slots: &str, microsoft: bool) -> Result<Vec<WavSlots>, String> {
    let last = |names: &[&str]| {
        (0..native.len())
            .rev()
            .find_map(|index| option(&native[index], native.get(index + 1), names))
    };
    let (Some("wav"), Some(input)) = (last(&["-f", "--input-format"]), last(&["-i", "--input"]))
    else {
        return match microsoft {
            true => Err("--microsoft-order takes a WAV input (--input-format wav)".to_owned()),
            false => Ok(Vec::new()),
        };
    };
    let labels: Vec<&str> = slots.split_whitespace().collect();
    unpadded(&[Input {
        name: "the input".to_owned(),
        files: vec![input.to_owned()],
        list: false,
        total: labels.len(),
        named: named(
            labels.iter().map(|l| Some(*l).filter(|l| *l != "-")),
            microsoft,
        ),
    }])
}

/// dee_measure_loudness: the one WAV input of a layout measured in a larger one, with that
/// one's input slots (`L R C LFE Ls Rs Cs -`).
pub fn loudness(native: &[String], slots: &str) -> Result<Vec<WavSlots>, String> {
    ddp(native, slots, false)
}

/// dee_ddp_encoder with a raw PCM input (`pcm_s24le:channels=4:..`) of only the layout's
/// channels. DEE takes the count from the format, so the format gets the padded count, and a
/// file gets its `sample_count`, which DEE would work out from the padded count.
pub fn ddp_pcm(native: &mut [String], slots: &str) -> Result<Vec<PcmSlots>, String> {
    let last = |names: &[&str]| {
        (0..native.len())
            .rev()
            .find(|&index| option(&native[index], native.get(index + 1), names).is_some())
    };
    let (Some(at), Some(input)) = (last(&["-f", "--input-format"]), last(&["-i", "--input"]))
    else {
        return Ok(Vec::new());
    };
    let value = |at: usize| match native[at].split_once('=') {
        Some((_, value)) if native[at].starts_with("--") => value.to_owned(),
        _ => native[at + 1].clone(),
    };
    let (format, path) = (value(at), value(input));
    let mut options: Vec<String> = format.split(':').map(str::to_owned).collect();
    let bytes = match options[0].as_str() {
        "pcm_s16le" => 2,
        "pcm_s24le" => 3,
        "pcm_f32le" => 4,
        _ => return Ok(Vec::new()),
    };
    let count = |option: &String| option.strip_prefix("channels=")?.parse::<usize>().ok();
    let Some((channels, count)) = options
        .iter()
        .enumerate()
        .find_map(|(i, o)| Some((i, count(o)?)))
    else {
        return Ok(Vec::new());
    };
    let labels: Vec<&str> = slots.split_whitespace().collect();
    let named: Vec<usize> = (0..labels.len()).filter(|i| labels[*i] != "-").collect();
    if count == labels.len() {
        return Ok(Vec::new());
    }
    if count != named.len() {
        return Err(format!(
            "the input has {count} channels; it takes {} (one per input slot) or {} (the \
             layout's channels in order)",
            labels.len(),
            named.len()
        ));
    }
    options[channels] = format!("channels={}", labels.len());
    let file = std::fs::metadata(&path).ok().filter(|m| m.is_file());
    if let (Some(file), false) = (file, format.contains(":sample_count=")) {
        options.push(format!(
            "sample_count={}",
            file.len() / (count * bytes) as u64
        ));
    }
    let padded = options.join(":");
    native[at] = match native[at].split_once('=') {
        Some((name, _)) if native[at].starts_with("--") => format!("{name}={padded}"),
        _ => {
            native[at + 1] = padded;
            native[at].clone()
        }
    };
    Ok(vec![PcmSlots {
        bytes,
        slots: WavSlots {
            total: labels.len(),
            slots: named,
            path,
        },
    }])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav(dir: &std::path::Path, name: &str, channels: u16) -> String {
        let mut bytes = b"RIFF\x24\0\0\0WAVEfmt \x10\0\0\0\x01\0".to_vec();
        bytes.extend_from_slice(&channels.to_le_bytes());
        bytes.extend_from_slice(&48000u32.to_le_bytes());
        bytes.extend_from_slice(&[0; 8]);
        bytes.extend_from_slice(b"data\0\0\0\0");
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        path.to_string_lossy().into_owned()
    }

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_six_one_wav_goes_to_the_meters_seven_one() {
        let dir = tempfile::tempdir().unwrap();
        let seven = wav(dir.path(), "seven.wav", 7);
        let (_, _, slots) = crate::help::METER_PADDED[0];
        let found = loudness(&args(&["-f", "wav", "-i", &seven]), slots).unwrap();
        assert_eq!(found[0].total, 8);
        assert_eq!(found[0].slots, [0, 1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn a_wav_with_the_layouts_channels_is_spread_over_its_slots() {
        let dir = tempfile::tempdir().unwrap();
        let (four, six) = (
            wav(dir.path(), "four.wav", 4),
            wav(dir.path(), "six.wav", 6),
        );
        let found = ddp(
            &args(&["--input-format=wav", "-i", &four]),
            "L R C - S -",
            false,
        )
        .unwrap();
        assert_eq!(found[0].slots, [0, 1, 2, 4]);
        assert_eq!((found[0].total, found[0].path.as_str()), (6, four.as_str()));
        // A padded WAV is read as before; any other count is refused.
        assert!(ddp(&args(&["-f", "wav", "-i", &six]), "L R C - S -", false)
            .unwrap()
            .is_empty());
        assert!(ddp(&args(&["-f", "wav", "-i", &four]), "L R C LFE Ls Rs", false).is_err());

        // Raw PCM names its count in the format, which gets the padded one.
        let pcm = dir.path().join("four.pcm");
        std::fs::write(&pcm, [0u8; 4 * 3 * 10]).unwrap();
        let pcm = pcm.to_string_lossy().into_owned();
        let mut native = args(&[
            "--input-format=pcm_s24le:channels=4:sample_rate=48000",
            "-i",
            &pcm,
        ]);
        let found = ddp_pcm(&mut native, "L R C - S -").unwrap();
        assert_eq!(
            (found[0].bytes, found[0].slots.slots.as_slice()),
            (3, &[0, 1, 2, 4][..])
        );
        assert_eq!(
            native[0],
            "--input-format=pcm_s24le:channels=6:sample_rate=48000:sample_count=10"
        );
        let pipe = "named_pipe:///x/in";
        let mut native = args(&[
            "-i",
            pipe,
            "--input-format",
            "pcm_s16le:channels=4:streaming=1",
        ]);
        assert_eq!(
            ddp_pcm(&mut native, "L R C - S -").unwrap()[0].slots.path,
            pipe
        );
        assert_eq!(native[3], "pcm_s16le:channels=6:streaming=1");
        let mut native = args(&["-f", "pcm_s16le:channels=5", "-i", pipe]);
        assert!(ddp_pcm(&mut native, "L R C - S -").is_err());

        assert!(output_pipe(&args(&[
            "-i",
            &four,
            "--output=named_pipe:///x/out"
        ])));
        assert!(!output_pipe(&args(&[
            "-i",
            "named_pipe:///x/in",
            "-o",
            &six
        ])));

        let run = |layout: &str, rest: &[&str]| {
            let mut native = args(&["--presentation", "8ch", "-f", "wav", "-i", &four]);
            native.extend(args(rest));
            dthd(&native, layout, false)
        };
        assert_eq!(run("4.0", &[]).unwrap()[0].slots, [0, 1, 2, 4]);
        // A 6ch layout does not explain the 8ch input.
        assert!(run("6ch=4.0-quad", &[]).is_err());
        // An input that fits neither way is refused here.
        let wrong = ["--presentation", "6ch", "-f", "wav", "-i", &four];
        assert!(run("4.0", &wrong)
            .unwrap_err()
            .contains("the 6ch input has 4 channels"));
        let fits = ["--presentation", "6ch", "-f", "wav", "-i", &six];
        assert_eq!(run("4.0", &fits).unwrap().len(), 1);
        // A 6ch input read as it is would be taken for an 8ch one of as many channels.
        let other = wav(dir.path(), "other.wav", 6);
        let native = [
            ["--presentation", "8ch", "-f", "wav", "-i", &six],
            ["--presentation", "6ch", "-f", "wav", "-i", &other],
        ];
        assert!(dthd(&args(&native.concat()), "8ch=6.0", false)
            .unwrap_err()
            .contains("both have 6 channels"));
    }

    #[test]
    fn a_wav_in_microsoft_order_goes_to_dees_slots() {
        let dir = tempfile::tempdir().unwrap();
        let file = |channels: u16| wav(dir.path(), &format!("{channels}.wav"), channels);
        let (six, seven, eight) = (file(6), file(7), file(8));
        let run = |input: &str, slots: &str| ddp(&args(&["-f", "wav", "-i", input]), slots, true);
        // 7.1: the rear pair comes before the side pair.
        let found = run(&eight, "L R C LFE Ls Rs Lrs Rrs").unwrap();
        assert_eq!(found[0].slots, [0, 1, 2, 3, 6, 7, 4, 5]);
        // 6.1 and 6.0: Cs comes before the side pair, and the file has no silent channel.
        let found = run(&seven, "L R C LFE Ls Rs Cs -").unwrap();
        assert_eq!(
            (found[0].total, &found[0].slots[..]),
            (8, &[0, 1, 2, 3, 6, 4, 5][..])
        );
        assert_eq!(
            run(&six, "L R C - Ls Rs Cs -").unwrap()[0].slots,
            [0, 1, 2, 6, 4, 5]
        );
        assert!(run(&eight, "L R C LFE Ls Rs Cs -")
            .unwrap_err()
            .contains("in Microsoft order it takes 7"));
        // Where the two orders agree, the input is read as with --unpadded.
        assert!(run(&eight, "L R C LFE Ls Rs Lts Rts").unwrap().is_empty());
        assert_eq!(run(&six, "L R C LFE Ls Rs Lts Rts").ok(), None);
        assert!(ddp(
            &args(&["-f", "pcm_s24le:channels=8", "-i", &eight]),
            "",
            true
        )
        .is_err());

        let run = |layout: &str, input: &str, format: &str| {
            let native = args(&["--presentation", "8ch", "-f", format, "-i", input]);
            dthd(&native, layout, true)
        };
        assert_eq!(
            run("7.1-center", &eight, "wav").unwrap()[0].slots,
            [0, 1, 2, 3, 6, 7, 4, 5]
        );
        assert_eq!(
            run("7.0", &seven, "wav").unwrap()[0].slots,
            [0, 1, 2, 6, 7, 4, 5]
        );
        // A list is in the order its files are given.
        let list = [eight.as_str(); 8].join(":");
        assert!(run("7.1", &list, "wav_list").unwrap().is_empty());
    }
}
