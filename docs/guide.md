# Working the Deep Work way with Cloister

Cloister is a notebook for the practices in Cal Newport's _Deep Work_: you plan your time,
work in long stretches without interruption, write down how it went, and stop at the end of
the day. This guide maps each practice to the screen that holds it, then shows a typical day
and week. You don't need the book to use the app, but the app follows it closely.

Cloister is not a Pomodoro timer. A session lasts as long as the work needs (90 minutes by
default), nothing tells you to take a break, and there are no ticking seconds. Pausing is
there for real interruptions, not as a rhythm.

## The practices and where they live

| Practice in the book                                                            | In Cloister                                                                                                                                                                                     | Screen         |
| ------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------- |
| **Ritualize** deep work: decide where you work, for how long, and by what rules | The session start form asks what you'll produce, where, your rules, and the length                                                                                                              | Focus (1)      |
| **Schedule every minute** of your day                                           | A time-block planner: deep, shallow, break, admin and commitment blocks. When the day goes off plan, _Re-plan from now_ keeps the past and every earlier version                                | Plan (2)       |
| **Quantify the depth** of your work                                             | Every session ends with a short log: the minutes that count, focus quality from 1 to 5, what got done, what distracted you                                                                      | Focus (1)      |
| **Execute like a business** (the 4 Disciplines of Execution)                    | One _wildly important goal_, a weekly target of deep hours as the _lead measure_, a scoreboard with your streak and a 12-week heatmap, and the weekly review as the _cadence of accountability_ | Scoreboard (3) |
| **Be lazy**: end the workday with a shutdown ritual                             | A checklist you edit, ending with _Shutdown complete_. Then a calm screen until the next morning                                                                                                | Shutdown (4)   |
| **Don't take breaks from distraction, take breaks from focus**                  | _Internet windows_: you decide in advance when distraction is allowed; outside them, your blocklist applies                                                                                     | Blocking (6)   |
| **Embrace boredom**: notice the urge, don't act on it                           | _Urge resisted_ (`D` during a session, or from the tray) counts each time you wanted to switch and didn't. The weekly review shows when urges cluster                                           | Focus (1)      |
| **Quit social media** during deep work, **drain the shallows**                  | Sites and apps on your blocklist are blocked during every deep session                                                                                                                          | Blocking (6)   |
| A regular **weekly review**                                                     | Six steps: hours against target, best and hardest sessions, distractions, a reflection, next week's target, next week's deep blocks                                                             | Review (5)     |

The numbers in brackets are the keys that open each screen.

## A typical day

1. **Morning: plan.** Open Plan (`2`) and lay out the day in blocks. Fixed hours (lectures,
   meetings, TA hours) are _commitments_; set them to repeat weekly once and every day starts
   from them, or import your timetable from an .ics file (Settings → Timetable). A
   commitment may overlap other blocks (they are drawn side by side): you choose which one
   you attend. Drawing on a lone commitment selects it: to overlap one, drag a block onto it
   or move it with Shift+↑↓. An event that runs past the end of your day is left out. Put your deep blocks
   where your energy is.
2. **Deep blocks: work.** On a deep block, press `S`. The session starts with the block's
   title as its intention, blocking turns on, and the main window can go: the tray and the
   small mini window show the minutes left. When you want to check something, press `D`
   instead.
3. **End of a session: log it.** Press `E`. Say how many minutes really counted, how good the
   focus was, what got done and what pulled you away. A crash or a sleeping laptop never adds
   time you didn't work.
4. **The day changes: re-plan.** A meeting overruns? Press `R` in Plan. The past stays as it
   was, you redraw the rest, and the earlier version is kept. Re-planning is the method
   working, not failing.
5. **Evening: shut down.** Open Shutdown (`4`), go through the checklist, and press
   _Shutdown complete_. Cloister shows a calm screen until the next day starts (04:00 by
   default). If something truly urgent comes up, _Reopen the workday_ is one click away, and
   the reopening is recorded.

## A typical week

- **Monday**: the scoreboard (`3`) shows this week's target and how many weeks in a row
  you've met it.
- **During the week**: sessions and their logs add up on the scoreboard. Only logged minutes
  count.
- **Friday** (or your chosen day): a reminder points you to the weekly review (`5`). Look at the
  hours, your best and hardest sessions and when urges came; write a few lines; set next
  week's target and place next week's deep blocks in the planner.

## Words the app uses

| Word                  | Meaning                                                                                                          |
| --------------------- | ---------------------------------------------------------------------------------------------------------------- |
| Deep block            | Time planned for cognitively demanding work, without distraction                                                 |
| Shallow block         | Work that doesn't need full focus: email, messages, small tasks                                                  |
| Admin, break          | Planning and logistics; rest                                                                                     |
| Commitment            | Fixed time that isn't yours to move: lectures, meetings, TA hours                                                |
| Session               | One stretch of deep work, started from the Focus screen or a deep block                                          |
| Log                   | The short record you write when a session ends                                                                   |
| Urge resisted         | A moment you wanted to switch to something easier and didn't                                                     |
| Internet window       | A time you allowed yourself in advance to be online freely                                                       |
| Wildly important goal | The one goal all this deep work serves, shown on the scoreboard                                                  |
| Shutdown complete     | The phrase that ends the ritual. Newport says it aloud; in Cloister it's the last button                         |
| Helper                | `cloister-blockd`, the small optional service that blocks sites. See [Site blocking](../README.md#site-blocking) |

## Your record

Everything you plan and log stays in one SQLite file on your computer. **Settings → Your
data** exports all of it to JSON or CSV whenever you want to look at your work another way.
