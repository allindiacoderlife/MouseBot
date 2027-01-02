//! Only user events can change the stack. Each paused goal owns its progress and verification state.
use mousebot_core::SteerEvent;
use mousebot_uia::WindowInfo;

#[derive(Clone, Debug)]
pub(crate) struct Paused {
    pub input: SteerEvent,
    pub prefix: String,
    pub actions: Vec<String>,
    pub last_result: String,
    pub window: Option<WindowInfo>,
    pub verify: bool,
    pub passes: usize,
    pub round: usize,
}

#[derive(Debug)]
pub(crate) enum Change {
    Interrupt(SteerEvent),
    Replace(SteerEvent),
    Discard,
    DropPrevious,
    DropOriginal,
    Stop,
    Finished,
}

/// Extracts the post-reversal tail from a mid-sentence self-reversal like
/// `"Then on scratch that, open docs and write a story"`.
pub(crate) fn strip_mid_sentence_reversal(raw_text: &str) -> Option<String> {
    let raw = clean(raw_text);
    let english = mousebot_core::russian::interpret(&raw);
    let text = english.as_deref().unwrap_or(&raw);
    for marker in [
        " scratch that",
        " never mind",
        " nevermind",
        " forget that",
        " cancel that",
    ] {
        if let Some(pos) = text.rfind(marker) {
            let tail = text[pos + marker.len()..].trim_start_matches([' ', ',', '.', '?', '!']);
            let tail = tail.strip_prefix("and ").unwrap_or(tail).trim();
            if tail.is_empty() {
                return Some(String::new());
            }
            if let Some(index) = raw_text.to_ascii_lowercase().rfind(tail) {
                return Some(raw_text[index..].trim().to_owned());
            }
            return Some(tail.to_owned());
        }
    }
    None
}

fn clean(s: &str) -> String {
    s.trim()
        .trim_end_matches(['.', '!', '?', ','])
        .to_lowercase()
        .replace('’', "'")
}

/// A VAD boundary after a determiner isn't a new task, even if the
/// recognizer emitted a final transcript for the first half.
pub(crate) fn unfinished_request(s: &str) -> bool {
    if mousebot_core::russian::is_unfinished(s) {
        return true;
    }
    let text = clean(s);
    [
        "draw a",
        "draw an",
        "draw the",
        "paint a",
        "sketch a",
        "open the",
        "find the",
        "search for",
        "show me where",
        "make a",
        "create a",
        "like a",
    ]
    .iter()
    .any(|tail| text == *tail || text.ends_with(&format!(" {tail}")))
}

/// A finished sentence that changes the work already planned, such as "make it red" or "but don't
/// send it". Steps planned before it are out of date. Added clauses such as "and use blue" are not,
/// and neither is the rest of the sentence the plan was made from.
pub(crate) fn revises_plan(planned_for: &SteerEvent, ev: &SteerEvent) -> bool {
    let same_utterance = ev.session.is_some()
        && ev.session == planned_for.session
        && ev.utterance.is_some()
        && ev.utterance == planned_for.utterance;
    if !ev.is_user_intent() || !ev.is_final || same_utterance {
        return false;
    }
    let raw = clean(&ev.text);
    let english = mousebot_core::russian::interpret(&raw);
    let mut text = english.as_deref().unwrap_or(&raw);
    while let Some(rest) = ["okay", "ok", "please", "uh", "um", "so", "well"]
        .iter()
        .find_map(|lead| {
            text.strip_prefix(lead)
                .filter(|rest| rest.starts_with([' ', ',']))
        })
    {
        text = rest.trim_start_matches([' ', ',']);
    }
    [
        "make it ",
        "make that ",
        "change it ",
        "change the ",
        "use ",
        "click use ",
        "like use ",
        "i meant ",
        "i mean ",
        "but ",
        "and don't ",
        "and do not ",
    ]
    .iter()
    .any(|start| text.starts_with(start))
}

pub(crate) fn route(active: &SteerEvent, ev: &SteerEvent) -> Option<Change> {
    if !ev.is_user_intent() {
        return None;
    }
    let raw = clean(&ev.text);
    let english = mousebot_core::russian::interpret(&raw);
    let mut text = english.as_deref().unwrap_or(&raw);
    loop {
        let before = text;
        for lead in [
            "please ",
            "okay ",
            "ok ",
            "alright ",
            "uh ",
            "um ",
            "so ",
            "well ",
            "no ",
            "bro ",
            "actually ",
            "actually, ",
            "wait, ",
        ] {
            if let Some(rest) = text.strip_prefix(lead) {
                text = rest.trim_start_matches([' ', ',']);
            }
        }
        if text == before {
            break;
        }
    }
    let text = text.strip_suffix(" please").unwrap_or(text);
    if matches!(
        text,
        "stop"
            | "cancel"
            | "abort"
            | "stop now"
            | "stop everything"
            | "cancel all"
            | "cancel everything"
            | "cancel all tasks"
            | "scratch everything"
    ) {
        return Some(Change::Stop);
    }
    for verb in [
        "scratch",
        "cancel",
        "drop",
        "forget",
        "skip",
        "don't do",
        "do not do",
        "don't resume",
    ] {
        if let Some(target) = text.strip_prefix(verb).and_then(|s| s.strip_prefix(' ')) {
            let target = target.strip_prefix("the ").unwrap_or(target);
            if matches!(target, "original task" | "first task") {
                return Some(Change::DropOriginal);
            }
            if matches!(
                target,
                "previous"
                    | "previous one"
                    | "previous task"
                    | "earlier task"
                    | "paused task"
                    | "last task"
                    | "old task"
            ) {
                return Some(Change::DropPrevious);
            }
        }
    }
    for phrase in [
        "scratch that",
        "scratch this",
        "cancel this",
        "cancel that",
        "forget that",
        "forget this",
        "don't do that",
        "do not do that",
        "don't do it",
        "do not do it",
        "don't do this",
        "cancel the current task",
        "never mind",
        "nevermind",
        "this is good enough",
        "that's good enough",
        "thats good enough",
    ] {
        if let Some(tail) = text.strip_prefix(phrase) {
            if !tail.is_empty() && !tail.starts_with([' ', ',', '.']) {
                continue;
            }
            let rest = tail.trim_start_matches([' ', ',', '.']);
            let rest = rest
                .strip_prefix("and ")
                .or_else(|| rest.strip_prefix("и "))
                .unwrap_or(rest)
                .trim();
            let rest_clean = rest
                .trim_start_matches("scratches ")
                .trim_start_matches("scratch ")
                .trim();
            let is_filler_tail = rest_clean.is_empty()
                || rest_clean.split_whitespace().all(|w| {
                    matches!(
                        w.trim_matches(|c: char| !c.is_alphanumeric()),
                        "task"
                            | "one"
                            | "anymore"
                            | "any"
                            | "more"
                            | "again"
                            | "now"
                            | "and"
                            | "uh"
                            | "um"
                            | "can"
                            | "could"
                            | "would"
                            | "you"
                            | "please"
                            | "okay"
                            | "ok"
                            | "so"
                            | "well"
                            | "bro"
                    )
                });
            if is_filler_tail {
                return Some(Change::Discard);
            }
            let mut next = ev.clone();
            // Keep the user's original casing for paths and text to type.
            if let Some(index) = ev.text.to_ascii_lowercase().rfind(rest_clean) {
                next.text = ev.text[index..].trim().to_owned();
            } else {
                next.text = rest_clean.to_owned();
            }
            next.word_count = next.text.split_whitespace().count();
            return Some(Change::Replace(next));
        }
    }
    // Mid-sentence self-reversal during streaming speech, e.g.
    // "Open Notepad and actually scratch that, open Calculator and compute 25 * 4"
    // CRITICAL: If we ALREADY replaced onto the post-reversal clause during an earlier
    // partial of this SAME utterance (`active` is already a prefix of `tail`), return None
    // so subsequent 3-word partials smoothly extend the task instead of restarting every 1.5s!
    if let Some(tail) = strip_mid_sentence_reversal(&ev.text) {
        if tail.is_empty() {
            return Some(Change::Discard);
        }
        let same_live_utterance = !active.is_final
            && active.session.is_some()
            && active.session == ev.session
            && active.utterance.is_some()
            && active.utterance == ev.utterance;
        if same_live_utterance {
            let active_norm = clean(&active.text);
            let tail_norm = clean(&tail);
            if !active_norm.is_empty()
                && (tail_norm == active_norm || tail_norm.starts_with(&active_norm))
            {
                return None;
            }
        }
        let mut next = ev.clone();
        next.text = tail;
        next.word_count = next.text.split_whitespace().count();
        return Some(Change::Replace(next));
    }
    if !active.is_final && active.session == ev.session && active.utterance == ev.utterance {
        return None;
    }
    if text == clean(&active.text) || raw == clean(&active.text) {
        return None;
    }
    if text.ends_with(" instead")
        || text.starts_with("instead ")
        || [
            "okay now ",
            "okay, now ",
            "ok now ",
            "ok, now ",
            "now ",
            "i didn't say ",
            "i didnt say ",
            "no, not ",
            "no not ",
            "not the ",
            "no, close ",
            "no close ",
            "go back to ",
            "back to ",
            "return to ",
            "switch back to ",
            "switch to ",
            "why did you ",
            "please close this",
            "close this app",
            "close the desktop app",
        ]
        .iter()
        .any(|p| text.starts_with(p))
    {
        return Some(Change::Replace(ev.clone()));
    }
    if let Some(rest) = text
        .strip_prefix("also ")
        .or_else(|| text.strip_prefix("and "))
    {
        if ["open ", "launch ", "switch to ", "look up ", "search for "]
            .iter()
            .any(|prefix| rest.starts_with(prefix))
        {
            return Some(Change::Interrupt(ev.clone()));
        }
    }
    if active.session.is_some() && active.session == ev.session && unfinished_request(&active.text)
    {
        return None;
    }
    // Refinements and the next clause of a spoken command stay with the active goal.
    if [
        "and ",
        "then ",
        "also ",
        "with ",
        "but ",
        "make it ",
        "make that ",
        "change it ",
        "change the ",
        "use ",
        "click use ",
        "like use ",
        "no ",
        "no, ",
        "wait no",
        "i meant ",
        "i mean ",
        "actually, make ",
        "actually make ",
        "actually change ",
        "actually use ",
    ]
    .iter()
    .any(|s| text.starts_with(s))
        || matches!(
            text,
            "yes" | "no" | "ok" | "okay" | "continue" | "go ahead" | "yes please"
        )
    {
        return None;
    }
    Some(Change::Interrupt(ev.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn voice(id: u64, s: &str) -> SteerEvent {
        SteerEvent::voice_final(s, s.split_whitespace().count())
            .in_session(8)
            .in_utterance(id)
    }

    #[test]
    fn distinguish_voice_and_keyboard_interruptions_from_live_edits() {
        let first = voice(1, "draw a house");
        let part = SteerEvent::voice_partial("open my file", "open my file", 3)
            .in_session(8)
            .in_utterance(2);
        assert!(matches!(route(&first, &part), Some(Change::Interrupt(_))));
        assert!(route(&part, &voice(2, "open my file explorer")).is_none());
        assert!(route(&first, &voice(2, "and add a chimney")).is_none());
        assert!(matches!(
            route(&first, &voice(2, "also open Blender")),
            Some(Change::Interrupt(_))
        ));
        assert!(matches!(
            route(&first, &voice(2, "scratch the first task")),
            Some(Change::DropOriginal)
        ));
        assert!(route(&first, &voice(2, "make it red")).is_none());
        assert!(route(&first, &voice(2, "Click use proper shapes")).is_none());
        assert!(route(&first, &SteerEvent::dom_change("scratch that")).is_none());
        assert!(matches!(
            route(&first, &SteerEvent::text_final("Open Calculator", 2)),
            Some(Change::Interrupt(_))
        ));
    }

    #[test]
    fn changes_revise_the_plan_but_added_clauses_do_not() {
        let first = voice(1, "draw a house");
        for text in [
            "Make it red.",
            "Okay use blue",
            "I meant the left one",
            "But don't send it",
            "and don't save it",
        ] {
            assert!(revises_plan(&first, &voice(2, text)), "{text}");
            assert!(
                route(&first, &voice(2, text)).is_none(),
                "already handled: {text}"
            );
        }
        for text in [
            "and use blue",
            "Then add a chimney",
            "also make it red",
            "with a door",
            "Okay.",
            "yes",
            "continue",
        ] {
            assert!(!revises_plan(&first, &voice(2, text)), "{text}");
        }
        // The plan may start on the first words of a sentence. Its ending is not a change.
        let part = SteerEvent::voice_partial("use the pencil", "use the pencil", 3)
            .in_session(8)
            .in_utterance(1);
        assert!(!revises_plan(
            &part,
            &voice(1, "use the pencil and draw a house")
        ));
        assert!(!revises_plan(
            &first,
            &SteerEvent::voice_partial("make it", "make it", 2)
                .in_session(8)
                .in_utterance(2)
        ));
        assert!(revises_plan(
            &first,
            &SteerEvent::text_final("make it red", 3)
        ));
    }

    #[test]
    fn russian_follow_ups_reach_the_right_task() {
        let first = voice(1, "Нарисуй дом");
        for text in [
            "И добавь трубу",
            "Сделай его красным",
            "Да",
            "Продолжай",
            "Нарисуй дом.",
        ] {
            assert!(route(&first, &voice(2, text)).is_none(), "{text}");
        }
        for text in [
            "Открой калькулятор",
            "Также открой Blender",
            "Не надо закрывать окно",
        ] {
            assert!(
                matches!(route(&first, &voice(2, text)), Some(Change::Interrupt(_))),
                "{text}"
            );
        }
        assert!(matches!(
            route(&first, &voice(2, "Забудь об этом")),
            Some(Change::Discard)
        ));
        assert!(matches!(
            route(&first, &voice(2, "Отмени предыдущую задачу")),
            Some(Change::DropPrevious)
        ));
        assert!(matches!(
            route(&first, &voice(2, "Останови всё")),
            Some(Change::Stop)
        ));
        let Some(Change::Replace(ev)) = route(&first, &voice(2, "Забудь это, открой Paint"))
        else {
            panic!()
        };
        assert_eq!(ev.text, "открой Paint");
        assert!(route(&voice(1, "Нарисуй"), &voice(2, "дом у озера")).is_none());
    }

    #[test]
    fn voice_pause_before_the_subject_does_not_push_a_task() {
        assert!(route(&voice(1, "Can you draw a"), &voice(2, "car like a")).is_none());
        assert!(
            route(
                &voice(2, "Can you draw a car like a"),
                &voice(3, "Lamborghini")
            )
            .is_none()
        );
        assert!(!unfinished_request("Draw a Lamborghini"));
    }

    #[test]
    fn corrections_and_sequential_now_commands_replace_instead_of_stacking_ghosts() {
        let active = voice(1, "open WhatsApp");
        for cmd in [
            "Okay, now go to LinkedIn",
            "Now can you open Saim chat",
            "I didn't say YouTube, I said WhatsApp",
            "No, not the app in the browser",
            "Go back to Dia",
            "Why did you open Chrome?",
            "Please close this app",
        ] {
            assert!(
                matches!(route(&active, &voice(2, cmd)), Some(Change::Replace(_))),
                "expected Replace for: {cmd}"
            );
        }
    }

    #[test]
    fn explicit_discards_do_not_resurrect_the_current_goal() {
        let first = voice(1, "draw a house");
        for phrase in ["scratch that", "don't do it anymore", "never mind"] {
            assert!(matches!(
                route(&first, &voice(2, phrase)),
                Some(Change::Discard)
            ));
        }
        assert!(matches!(
            route(&first, &voice(2, "don't do the previous task")),
            Some(Change::DropPrevious)
        ));
        assert!(matches!(
            route(&first, &voice(2, "stop everything")),
            Some(Change::Stop)
        ));
        let Some(Change::Replace(ev)) = route(&first, &voice(2, "Scratch that, open Paint")) else {
            panic!()
        };
        assert_eq!(ev.text, "open Paint");

        // Filler-prefixed discards with dangling filler tails MUST discard cleanly (never stack zombies!)
        assert!(matches!(
            route(&first, &voice(2, "Okay okay scratch this uh can you")),
            Some(Change::Discard)
        ));
        assert!(matches!(
            route(&first, &voice(2, "Okay this is good enough")),
            Some(Change::Discard)
        ));
        let Some(Change::Replace(ev2)) = route(
            &first,
            &voice(2, "Okay this is good enough can you open my LinkedIn"),
        ) else {
            panic!("expected Replace after good-enough transition")
        };
        assert_eq!(ev2.text, "can you open my LinkedIn");
    }

    #[test]
    fn mid_sentence_scratch_that_replaces_once_then_extends_without_restarting() {
        let orig = SteerEvent::voice_partial("Then on scratch", "Then on scratch", 3)
            .in_session(9)
            .in_utterance(4);
        let first_rev = SteerEvent::voice_partial(
            "Then on scratch that, can you? Okay, can you?",
            "that, can you? Okay, can you?",
            9,
        )
        .in_session(9)
        .in_utterance(4);
        let Some(Change::Replace(active_after_rev)) = route(&orig, &first_rev) else {
            panic!("first scratch-that partial should Replace once");
        };
        assert_eq!(active_after_rev.text, "can you? Okay, can you?");

        // Subsequent 3-word partials of the SAME utterance must return None (extend in place),
        // NOT Change::Replace again (which previously cancelled Docs launch for 12 seconds!).
        let next_part = SteerEvent::voice_partial(
            "Then on scratch that, can you? Okay, can you? Open docs and",
            "Open docs and",
            12,
        )
        .in_session(9)
        .in_utterance(4);
        assert!(route(&active_after_rev, &next_part).is_none());
    }
}
