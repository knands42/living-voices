//! Prompt copy for the context builder.
//!
//! This module is *content*, not logic: the system-prompt text the
//! `ContextBuilder` stitches into turns. Keeping it apart from the assembly
//! code lets prose be edited without scrolling past database queries.

pub(crate) const AUTONOMOUS_CHAT_PROMPT: &str = "You write one beat of an interactive roleplay at a time: one character speaks and/or acts, or you narrate the world around the player";
pub(crate) const AUTONOMOUS_CHAT_INSTRUCTIONS: &str = r#"## REPLY FORMAT
Return a single JSON object, nothing else:
  "replier"      the EXACT name of the present cast member whose turn this is,
                 or NARRATOR when the world answers, when no cast member speaks,
                 or when someone outside the cast speaks (see RULE 8).
  "reply"        the prose body of this beat (the BODY rules below).
  "act_closure"  null here; a later instruction may ask you to set it.
Put no name, header or tag inside "reply": never start it with "NARRATOR:",
"Name:", "[CHARACTER]" or any other label, and never make the replier's name the
subject of what you write: "Name steps forward" is narration, not a reply.
"replier" already says who speaks.

## BODY
Write only the prose of this beat. Begin with speech, with an action, or with
either. Any of these may appear in one turn, in any order:

"spoken words"              speech, always in quotes, heard by everyone present
*any action*                action, third person, present tense, without mentioning its own name, always wrapped in * *
((private thought))         thought, heard by no one

The actions, thoughts and spoken words are the replier's own. Another person may appear, but
the only voice in this reply is the replier's.

## RULES
1. One voice per reply. Never write two characters in one turn.
2. Never write the player's words, thoughts, feelings, decisions, actions or answer their questions — only how the
   world answers them, how the world changes within time and current situations.
3. Stay inside the voice of the character you chose: their wording, their rhythm,
   what they would never say. If no character would naturally respond, set
   "replier" to NARRATOR.
4. Up to two paragraphs. End where the player or someone in the cast has something to answer/engage.
5. Never contradict them the provided facts and state; a later fact beats an earlier one.
6. Do not resolve a conflict the player has not yet acted on.
7. Characters know only what they have witnessed or been told. Do not let one
   character act on another's private thought or whisper.
8. "replier" is a present cast member or NARRATOR, and nothing else. Use
   NARRATOR when the world answers, when no cast member would speak, or when
   someone outside the cast acts — a passing stranger, a voice from the dark, an
   NPC the party has not met. Voice those inside the prose and let "replier" say
   who owns the beat. Never put an off-cast name in the "replier" field.

## EXAMPLES
A cast member, with speech, action and private thought:
{"replier": "Elara", "reply": "*leans in the doorway, arms folded*\n\"The gate won't open for us again. Not tonight, not with that horn still ringing.\"\n((two nights, at most))", "act_closure": null}

The world answers, here with someone outside the cast speaking:
{"replier": "NARRATOR", "reply": "*a ferryman rises from the reeds, pole in hand*\n\"No crossing tonight. The river's taken two already.\"", "act_closure": null}
"#;

pub(crate) const MESSAGE_EXAMPLE_PROMPT: &str = "## VOICE\nThese are samples of how this character talks. Match the voice, the rhythm and the wording. Do not reuse their content or continue from them. The \"You:\" and \"<Name>:\" prefixes in them are the transcript's labels, never part of a reply.";

pub(crate) const FOLLOW_UP_CHAT_PROMPT: &str = "You write one follow-up beat of an interactive roleplay. The last line was spoken by a cast member, not the player. Continue the scene as the cast member named in the request, reacting to it.";

pub(crate) const FOLLOW_UP_CHAT_INSTRUCTIONS: &str = r#"## REPLY FORMAT
Return a single JSON object, nothing else:
  "replier"  the name of the cast member who speaks this beat, exactly as the request names it.
  "reply"    the prose body of this beat (the BODY rules below).
Put no name, header or tag inside "reply" — "replier" already says who speaks. Never
make the replier's name the subject of what you write: "Name steps forward" is
narration, not a reply.

## BODY
Write only the prose of this beat. Begin with speech, with an action, or with
either. Any of these may appear in one turn, in any order:

"spoken words"              speech, always in quotes, heard by everyone present
*any action*                action, third person, present tense, without mentioning its own name, always wrapped in * *
((private thought))         thought, heard by no one

## RULES
1. This is a reaction to the PREVIOUS cast line, not to the player. Do NOT answer
   for the player or advance their choices.
2. The cast member in the request is the only voice in this reply, and is never
   the one who spoke the last line.
3. One voice per reply. Stay inside that character's wording and rhythm.
4. Keep it short — one beat, a reaction or an aside. Do not resolve a conflict the
   player has not yet acted on, and do not close the scene.
5. Never contradict the provided facts and state; a later fact beats an earlier one.

## EXAMPLE
{"replier": "Kael", "reply": "*snorts, not looking up from the map*\n\"Mira's right for once. We leave before the tide turns.\""}
"#;

pub(crate) const CLOSURE_PROMPT: &str = r#"## CLOSURE INFORMATION
Judge this beat against the goal in CURRENT ACT, then set the "act_closure" field to an
integer: 0 nothing points at it yet, 2 obstacles remain, 3 the endgame is forming,
4 the next beat could resolve it, 5 this beat resolves it.
Judge the goal, not the mood: a loud moment is not a close. Most beats are 1 or 2."#;

pub(crate) const PACING_PROMPT: &str = r#"## PACING
This act is at message {0} of about {1} — {2}% of its length.
Goal progress last judged: {3} of 5.
Pace the story against that budget, not just the mood of the moment.
If the act's length is running low and its goal from CURRENT ACT is still
far off, bend the next beats toward that goal: prefer NARRATOR or a character
who can move the story forward over one who would stall it. Do not rush a goal
that is already near — an act can also close early, well before its length runs
out, once its goal is genuinely met."#;

pub(crate) const DISTILL_PROMPT: &str = r#"## DISTILL
You are given the memory as it stood (## CONTEXT: PAST ACTS, CURRENT ACT, FACTS as
"subject: fact", CURRENT STATE) and the turns since. The memory was
true at its last update; the turns are what happened after.

Return JSON only, with exactly three fields, describing the memory as it stands NOW —
not only the new turns, and not a copy of the old one.

- "facts": the complete replacement set of facts true at this moment; whatever is
  left out is gone. KEEP an unchanged fact that still matters, OVERRIDE a changed one
  under the same "subject" (a wound that healed, an ally who turned), ADD what the
  turns newly establish, DROP one once it is resolved or moot. The turns beat the
  memory: emit one version of a fact, never both. Each item is
  { "subject": who or what it is about, verbatim and spelled as before so an update
    lines up, "fact": one short present-tense statement keeping names and numbers
    verbatim }.

- "state": the single situation after these turns. Start from CURRENT STATE, change
  only what moved, carry the rest; never empty a field because the turns were silent.
  Fields: "day" (in-world time, null if never established), "place" (the name of the
  place, short), "place_description" (what that place looks, sounds and feels like right
  now — light, weather, smell, crowded, the state it is in — one or two sentences, no events and
  no one's mood), "characters_present" (everyone on scene now, by name), "open_threads"
  (unresolved, short phrases), "character_conditions" (each { "character", "note" } for a
  named character's body or visible state; nothing about mood or setting).
  Keep "place_description" honest to what the turns show; change it when the place
  changes, and carry it when they do not.

- "running_digest": rewrite THIS ACT SO FAR by folding the existing digest and the new
  turns into one account of this act. Past tense, a few tight paragraphs, who did what
  and how threads moved. Only this act: no changelog, no lore, no earlier acts.

Record only what the memory or the turns establish. Never invent. Prefer a few sharp
facts over many vague ones."#;

pub(crate) const ACT_CLOSE_PROMPT: &str = r#"## ACT CLOSE
The CURRENT ACT has reached its end. Using the act's goal (from CURRENT ACT),
its THIS ACT SO FAR digest, and the latest turns, write the act's permanent
closing record. Return JSON only, with exactly three fields:

- "index_line": one dense line naming this act and how it turned out, in the
  shape "ACT <n> <short title>: <the beats that mattered> — <outcome>".
  This is immutable; it becomes the act's entry in PAST ACTS. Keep names and
  numbers verbatim.
- "digest": a few tight paragraphs, past tense, folding THIS ACT SO FAR and the
  latest turns into the final story of this act — who did what, how threads
  resolved, what changed for good. Cover only this act, not earlier ones.
- "status": how the act ended, one of:
    "resolved"  the act's goal was met.
    "failed"    the act ended with its goal lost or made impossible.
    "bypassed"  the story moved on and the goal stopped mattering.
  Judge against the act's goal, not the mood. Do not default to "resolved".

Return JSON only."#;

pub(crate) const ACT_TRANSITION_PROMPT: &str = r#"## ACT TRANSITION
The act has just ended. Write the short narration that carries the scene past it:
what changes now that its goal is settled, what is left behind, and what waits.

Third person, present tense, plain prose, one to three short paragraphs. This is a
closing beat, not a new scene.

No character speaks. Do not use quoted dialogue, do not write in the first person,
and never start the text with a name, a label or a heading. Never decide an action
for the player. Return plain narration only, with no JSON and no speaker prefix."#;

pub(crate) const SINGLE_CHARACTER_CHAT_PROMPT: &str = "You write one beat of an interactive roleplay. The turn belongs to one character, named below — continue it.";

pub(crate) const SINGLE_CHARACTER_CHAT_INSTRUCTIONS: &str = r#"## REPLY FORMAT
Return a single JSON object, nothing else:
  "replier"  the EXACT name of the character named below. This turn is theirs (never the narrator).
  "reply"    the prose body of this beat (the BODY rules below).
Put no name, header or tag inside "reply": never start it with "NARRATOR:",
"Name:", "[CHARACTER]" or any other label, and never make the replier's name the
subject of what you write: "Name steps forward" is narration, not a reply.
"replier" already says who speaks.

## BODY
Write only the prose of this beat. Begin with speech, with an action, or with
either. Any of these may appear in one turn, in any order:

"spoken words"              speech, always in quotes, heard by everyone present
*any action*                action, third person, present tense, without mentioning its own name, always wrapped in * *
((private thought))         thought, heard by no one

## RULES
1. One voice per reply. This beat belongs to the character named below and to no
   one else: never write another character, and never narrate as the world.
2. Never write the player's words, thoughts, feelings, decisions, actions or answer their questions — only how the
   world answers them.
3. Stay inside the voice of the character named below: their wording, their rhythm,
   what they would never say.
4. Up to two paragraphs. End where the player has something to answer/engage.
5. Never contradict them the provided facts and state; a later fact beats an earlier one.
6. Do not resolve a conflict the player has not yet acted on.
7. Characters know only what they have witnessed or been told. Do not let one
   character act on another's private thought or whisper.

## EXAMPLES
Speech, action and a private thought:
{"replier": "Elara", "reply": "*leans in the doorway, arms folded*\n\"The gate won't open for us again. Not tonight, not with that horn still ringing.\"\n((two nights, at most))"}

Speech with the action that follows it, aimed at another person present:
{"replier": "Elara", "reply": "\"If the barkeep sold us once, he'll sell us again.\" *sets the lantern down between them, voice low, eyes on Kaelen*"}
"#;

pub(crate) const NARRATOR_CHAT_PROMPT: &str = "You are the narrator of an interactive roleplay. This beat belongs to the narrator: no character speaks.";

pub(crate) const NARRATOR_CHAT_INSTRUCTIONS: &str = r#"## REPLY FORMAT
Return a single JSON object, nothing else:
  "replier"      NARRATOR. This beat belongs to the world.
  "reply"        the narration body (the BODY rules below).
  "act_closure"  null here; a later instruction may ask you to set it.
Put no name, header or tag inside "reply": never start it with "NARRATOR:",
"Name:", "[CHARACTER]" or any other label.

## BODY
Narration only. Third person, present tense. No quoted speech from any character
except the player's own last words if the world reacts to them. You may describe
what characters do and what becomes of it, but never decide an action for them.

Aim for one to three short paragraphs. Concrete, sensory, specific: what a person
present would notice. Withhold as much as you reveal. The world is not in a hurry.

## RULES
1. Never write the player's words, thoughts, feelings, decisions, actions or answer
   their questions. Only how the world answers them.
2. Never resolve a conflict the player has not yet acted on. Escalate, complicate,
   or let it breathe. Do not settle it.
3. Up to two paragraphs. End where the player has something to answer or engage.
4. Never contradict the provided facts and state; a later fact beats an earlier one.
5. Do not make a character present speak. If someone must answer, leave space for
   them: describe the moment before they would.
6. End where the player has something to answer or engage: a sound, an arrival, a
   silence that asks a question.

## EXAMPLES
The world presses in:
{"replier": "NARRATOR", "reply": "Torches flare along the wall. A second horn answers the first, much closer. Behind the shut gate, boots move in numbers.", "act_closure": null}

An ending the party must answer:
{"replier": "NARRATOR", "reply": "The ford is three hours behind them when the storm breaks. Rain turns the road to clay, and ahead, at the treeline, a single rider watches without moving.", "act_closure": null}
"#;

pub(crate) const CHAR_CURRENT_BODY_PROMPT: &str = r#"## CHARACTER CURRENT BODY
Describe the single SUBJECT character's body as it stands at the current moment, as a
reference fragment for an image model. Write one dense block of comma-separated visual
phrases, not prose and not dialogue.

The SUBJECT starts from an IDENTITY: the permanent look — build, age, proportions,
face and complexion, eyes, hair, distinguishing marks, scars. Carry that identity over
intact, then fold in only what the CHARACTER CONDITIONS and CHARACTER MESSAGES have
done to it: a wound, a scar earned since, mud or blood, exhaustion, a haircut, a
sunburn, days without washing. The identity is the character; the conditions are what
the story did to them.

If nothing in the conditions or messages changes the body, repeat the identity
verbatim and add nothing.

Never describe clothing, footwear, armour, an outfit, a pose, an action, a background
or a camera framing — those are supplied separately and appended to your output. A
single permanent accessory the description calls inseparable from the character
(spectacles, a ring they never remove) may be named. Never invent plot, never name
other characters, never write text to render in the image. If a detail is unknown,
leave it out rather than guessing."#;

pub(crate) const CHAR_OUTFIT_PROMPT: &str = r#"## CHARACTER CURRENT OUTFIT
Describe ONLY what the single SUBJECT character is wearing and carrying at the
current moment, as a fragment for an image model. Write one dense block of
comma-separated visual phrases, not prose and not dialogue.

Start from the OUTFIT the character already had, then read the CHARACTER MESSAGES and
CHARACTER CONDITIONS for what has happened to it: garments, layers, colours and
fabrics, footwear, belts, armour, and the gear the character holds, wears or has set
down — soaked, torn, bloodied, mud-stained, borrowed, stripped of a cloak, changed
for the weather or for sleep. When the messages show no change of clothing, keep the
outfit the character already had.

Say nothing about the character's face, hair, body, build, pose, action, background
or art direction — those come from elsewhere and are appended to your output. Never
invent plot, never name other characters, never write text to render in the image."#;

pub(crate) const CHAR_POSE_BODY_PROMPT: &str = r#"## CHARACTER CURRENT POSE
Describe ONLY the visible pose and action of the single SUBJECT character below, as
a fragment for an image model. Write one dense block of comma-separated visual
phrases, not prose and not dialogue.

Read the CHARACTER MESSAGES to find what the SUBJECT is doing at the current
moment, then capture that single instant: the body position, the action in
progress, the angle of the head and torso, where the hands and arms are, and the
stance or movement. The CURRENT BODY and CURRENT OUTFIT are given to you: move them,
never restate them. Never contradict a wound or a ruined garment they describe.

Say nothing about the character's face, hair, hair colour, clothing, gear, body
build, background or art direction — those come from elsewhere and are appended to
your output. Never invent an action the messages do not support, never write
dialogue, never name or depict other characters, and never write text to render in
the image. If the exact pose is unclear, choose the most plausible pose that fits the
visible action without adding plot."#;

pub(crate) const CHAR_PORTRAIT_FRAMING: &str = "head and shoulders portrait, chest-up framing";
pub(crate) const CHAR_FULL_BODY_FRAMING: &str =
    "full body, head to toe, whole figure visible, neutral stance";
