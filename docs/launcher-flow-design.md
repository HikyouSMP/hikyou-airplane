# Launcher flow design

Status: proposal for review, not an implementation spec. This revisits the
assumption in `design-foundations.md` that the ideal visible UI is zero. Keep
what helps a player know where they are, predict what an action will do, or
recover from it. Minimize decisions and uncertainty, not the number of marks.

First implementation: the ordinary window opens on the saved destinations
view. Known locally running worlds are listed first at load time; presence
updates do not move rows. The destination row starts entry explicitly. The
map is a separate, optional row expansion rather than an automatic hover
replacement. Failure stays with the initiating row; departing the create or
detail view restores focus. This does not introduce remote presence, link
acceptance, or a native shortcut surface.

Direct multiplayer uses only the feature declared by Mojang's version
metadata. The launcher does not enable the optional Quick Play history file.
If the metadata does not declare direct entry, the attempt explains the
manual Multiplayer alternative. Starting the Java process is not proof that
the player has entered; keep the originating launcher surface available.

## Product decision: design both sides of one evening

For the first private multiplayer release, design for two friends continuing
something they started together. The persistent object is their named place;
hosting and joining are roles in one visit, not two products. Opening for named
friends is a deliberate action, not a side effect of solo play. A host should
not have to send setup instructions, announce technical readiness, or resend
the invite every evening. The guest still decides whether and when to enter.
Public discovery, host handoff, and a parallel chat service are outside this
first promise. This is the design target, not a claim of shipped remote support.

Assess the experience from invitation through the next visit. Can the two
players build together without coordinating IPs, versions, or links a second
time? If the relay fails while Paper is running, show that the world is open
locally but not reachable by friends. Do not claim that a particular guest was
admitted until that is actually known. A guest without access is not offline.

### Expression follows meaning

- Use words for identity, audience, consequences, uncertainty, and recovery.
  A return arrow can stand alone in a familiar position with an accessible
  name; a bare power icon cannot explain who can enter or who will be removed.
- Use terrain for recognition and measured movement for presence. No fake
  activity when a world is empty or unreachable. Keep map motion distinct
  from input feedback. For a signature detail, try two overlapping paper slips
  that briefly separate on **successful** invite copy; name the action, keep
  the target still, and show success in words even with motion disabled.
- First dark palette to prototype (not shipped tokens): stone `#202321`,
  chalk `#EEEFE8`, secondary text `#B3BBB1`, leaf `#AFCD8F` for the available
  next action, fired clay `#F2A18E` for an issue needing attention. Most color
  should come from the world itself. Green is not verification. Verify actual
  adjacent colors in each state; the text-to-stone ratios alone are not UI QA.
- Run the same two-person scenario with an unavailable relay, an inactive host,
  and a returning guest. Observe actual entry and where anyone has to ask the
  other person for technical help. Voluntary conversation is a success, not
  friction. Do not optimize for fewer messages or shorter sessions.

## What the home is for

The working hypothesis is that the main visit starts with "is anyone playing?"
and that "open a world for my friends" is a close second. This is a product
priority to test, not measured usage. A destination the player can return to is
the stable object; a live session indicates what is happening there now. Home
shows only known destinations and their availability. An invite takes the player
straight to its destination and does not send them through Home. A future public
catalogue does not control the hierarchy of this screen.

## Storyboards

| Moment | What the player sees first | Action, continuity, and recovery |
| --- | --- | --- |
| An existing place is joinable | "Open now", destination name, and friends present when verified | The destination itself is the click target. Hover and keyboard focus can reveal context; neither starts Minecraft. The same destination stays visible while preparing and connecting. |
| Several places are joinable | A short set of named destinations with stable ordering | Give the set one visual focal area. Do not force a single top pick or put a large green button on each. Do not change targets under the pointer on a background refresh. |
| Nothing is currently joinable | An honest distinction between confirmed closed and unknown, then "Open a world" | Make opening the main available action. Keep familiar places reachable, but never make disabled or unconfirmed destinations look joinable. A fresh install also has a visible way to open an invite link. |
| I choose to host | The choice between continuing a previous world and making a new one | Keep the home exit and the chosen world identifiable. Ask for required decisions when they matter, not alongside server settings. Prepare in place; after confirmed readiness, promote "Copy invite". |
| I am waiting or something fails | The original destination, actual phase, and result | Show preparing, starting Minecraft, and connecting only when known. Cancel while safe; otherwise let the player leave the surface without silently stopping a game or server. On failure keep the context, explain it and offer a relevant retry or return. |

## Layout and motion rules

- Keep a stable play/home anchor through the ordinary window. Show an explicit
  back action on subordinate views; return to the originating focus and scroll.
  Escape dismisses a transient surface, never implicitly starts or stops a world.
- Start at 4 px increments: 8 px within related information, 16 px between rows,
  32 px between groups, 32-48 px of outer space at normal window sizes. Use full
  self-contained targets (44 px minimum proposed for main actions) instead of
  padding a small icon with decorative space. At narrower widths reduce outer
  margins before shrinking labels or actions. This is a layout scale, not a
  constraint on optical corrections, line height, or a one-pixel divider.
- Test the reading path: current context, focal task, action, optional detail.
  Do not rely on an assumed Z-shaped eye path. Do not add a footer or duplicate
  navigation bars unless something needs to stay in that position.
- The proposed motion says which object changed, not that a new screen appeared.
  Respond to input immediately. Let contextual content establish itself without
  moving the click target; keep the selected name and location as progress
  replaces idle details. Use short motion as an initial test, not a delay or a
  prerequisite to input. Honor reduced motion and communicate progress without
  depending on animation. Late preview data must not replace the wrong context.

## What is deliberately absent

No detail pane taking permanent space without an active purpose, always-on
chat, avatars, a settings grid or version badges on Home, public discovery,
automatic game start on selection, or a dashboard of hosting operations.
Map and chat are contextual only when they help the current decision and the
data can be shown. They never block an otherwise valid join.

## What to test before production changes

Storyboard the same destination through available, clicked, waiting, failed,
and back. Then storyboard no open destinations, resume a world, and copy an
invite. Check where someone acts first without instructions, whether they can
correct a wrong choice, and whether delayed data or a live update moves the
target. Compare layout alternatives on these tasks rather than on screenshots
alone. A desktop shortcut overlay can reuse the chosen entry behavior later;
it should not be a second design competing for the same purpose.
