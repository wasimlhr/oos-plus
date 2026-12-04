# Measurements

Standard and pair measurements, the measurement catalogue, statistics, the gate and the reference levels. Values use base units, phase in degrees and duty or overshoot in percent. Unavailable or pending values are `9.9E37`. `*OPC?` does not wait for these calculations. Readout rows are separated by semicolons: standard rows are `ITEM,SOURCE,value`, pairs `ITEM,A,B,value`, catalogue rows `CAT<id>,A,B,C,D,value`, DVM and counter rows `DVM,mode,SOURCE,value` and `COUNTER,mode,SOURCE,value`, Eye rows `FIGURE,value`.

Menu location: Measurements (Add, Source A / B, Gate, Reference preset, Level type, Low / mid / high level, Statistics, Copy to, Remove, Clear all).

The measurement list belongs to the view shown (`:DISPlay:VIEW`, Display > Views): `:MEASure:ITEM`, `:MEASure:CLEar`, `:MEASure:STRip?`, the statistics switches and the gate read and change the list of that view only, so each view can measure something else. The shared reference levels and thresholds (`:MEASure:REFS`, `:MEASure:SETup:*`) are those of the scope and are the same in every view.

Part of the [SCPI reference](README.md).

## Commands

### Readouts and rows

| Command | Set/Query | Parameters and range | Default | Menu equivalent | Notes | What it does | See also |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `:MEASure:SOURce` | Set / Query | `<A>[,<B>]` Default Measure source(s); query returns A. Sources are `CHANn\|Rn`. | `CHAN1` | Measure > Source A | Rigol-compatible |
| `:MEASure:SLOT<n>` | Set / Query | `<item>[,<A>[,<B>]]`, n = 1 to 99. Set: add the measurement as `:MEASure:ITEM` does (same items and sources, `MATH<n>` too) and give the row the number `n`; the row shows the badge `M<n>` in the table. A slot that is in use gives its old row up (the row leaves the table); a row that has another number moves. Query `:MEASure:SLOT<n>?` answers the value of the row as the table shows it (`9.9E37` while it is not computed yet). An empty slot is the error `-221`, saying which slot, never `9.9E37`. | - | Measurements > Add (the badge M<n>) | OOS extension | Adds a measurement to the numbered slot MEAS<n>, so it is computed and is a row of the measurement table on the screen, and reads its value back by the number; an empty slot is an error with its reason. | `:MEASure:SLOT<n>:ITEM`, `:MEASure:SLOT<n>:CLEar`, `:MEASure:SLOT:LIST`, `:MEASure:ITEM`, `:MEASure:STRip` |
| `:MEASure:SLOT<n>:ITEM` | Query | What the slot measures as `:MEASure:STRip?` writes it, without the value: `VPP,CHAN1`, `RRDELAY,CHAN1,CHAN2` (a math source reads `R<k>`, the reference slot that holds its copy). An empty slot is the error `-221`. | - | - | OOS extension | Says which item and which sources the numbered measurement slot holds. | `:MEASure:SLOT<n>`, `:MEASure:SLOT:LIST` |
| `:MEASure:SLOT<n>:CLEar` | Action | Empty slot `n` and take its row off the table; an empty slot is left as it is. | - | Measurements > Remove | OOS extension | Empties a numbered measurement slot and removes its row from the measurement table. | `:MEASure:SLOT<n>`, `:MEASure:CLEar`, `:MEASure:ITEM:REMove` |
| `:MEASure:SLOT:LIST` | Query | The slots in use, by number: `<n>,<ITEM>,<source>[,<source>],<value>` separated by semicolons; empty when none is. | - | - | OOS extension | Lists the numbered measurement slots that are in use, each with what it measures and its value. | `:MEASure:SLOT<n>`, `:MEASure:STRip` |
| `:MEASure:CLEar` | Action | Clear standard, pair and catalog selections through the shared statistics reset. | - | Measurements > Clear all | Rigol-compatible |
| `:MEASure:STRip` | Query | Configured standard/pair/catalog rows, then enabled DVM/counter rows. | - | Measurements > Read all measurement values | OOS extension |
| `:MEASure:PENDing` | Query | `1` while the measurements of the record shown are still computed (in the background, a catalogue row, or a queried item, ref or pair measurement), else `0`. A value read meanwhile answers `9.9E37` like one that does not exist. `0` can still be of the previous record: after `:SINGle`, wait until `:TRIGger:STATus?` answers `STOP`, then for `0`, then read. | - | Measurements > Computing | OOS extension |
| `:MEASure:READout` | Query | Strip rows plus Eye figures when that analysis page is active. | - | Measurements > Read all measurement values | OOS extension |
| `:MEASure:COPY` | Action | `<source>` Copy the measurements of Source A to another source | - | Measurements > Copy to | OOS extension |
| `:MEASure:ITEM:REMove` | Action | `<n>` Remove one row, by its number in `:MEASure:STRip?` order, or by item and source | - | Measurements > Remove | OOS extension |
| `:MEASure:CATalog:ITEM` | Set / Query | `<id>[,A[,B[,C[,D]]]]` Add the catalogue row `id` on the given sources (defaults: the current Source A, B, C, D); a row already there is left. The query `:MEASure:CATalog:ITEM? <id>[,A,...]` answers its value (`9.9E37` when none) | - | Measurements > Add (catalogue) | OOS extension |
| `:MEASure:CATalog:SOURceC` | Set / Query | Source C or D of the Add page. | `CH3` | Measure > Source C | OOS extension |
| `:MEASure:CATalog:SOURceD` | Set / Query | Source C or D of the Add page. | `CH4` | Measure > Source D | OOS extension |
| `:MEASure:ITEM` | Set / Query | `<item>[,<A>[,<B>]]` Set: add a standard or pair readout (duplicates keep statistics and Single); a source may be `MATH<n>`, which the row reads from a copy of the math result in a reference slot (the copy is hidden, so no R<k> is drawn and Studio offers no SIM; `:REFerence:SHOW` shows it) (-221 when the result is not ready). Query `:MEASure:ITEM? <item>[,<source>]` answers a standard scalar (the source may be `MATH<n>`: the item over the whole record of that math channel), `:MEASure:ITEM? <pair>,<A>,<B>` a pair scalar with physical-time alignment; the default source is the Measure selection. Items: see [Measure](measure.md#items). | - | Measurements > Add standard measurement | Rigol-compatible. `9.9E37` when no value exists. |
| `:MEASure:SETup:MID` | Set / Query | `50` only: edges are timed at half the amplitude | `50` | - | fork command; name not verified against the DHO guide |
| `:MEASure:THReshold:TYPE` | Set / Query | `PERCent` only | `PERC` | - | fork command; name not verified against the DHO guide |
| `:MEASure:THReshold:DEFault` | Action | Thresholds back to 10 % and 90 % | - | - | fork command; name not verified against the DHO guide |
| `:MEASure:AREA` | Set / Query | `MAIN` only: measurements read the main record | `MAIN` | - | fork command; name not verified against the DHO guide |
| `:MEASure:AMP:TYPE` | Set / Query | `MANual` only (top and base from the histogram) | `MAN` | - | fork command; name not verified against the DHO guide |
| `:MEASure:AMP:MANual:{TOP\|BASE}` | Set / Query | `HISTogram` only | `HIST` | - | fork command; name not verified against the DHO guide |
| `:MEASure:STRip:DOCK` | Set / Query | `UNDer`, `LEFT`, `RIGHt`, `ABOVe`, `HIDDen` | `UNDER` | Measure > Results strip | fork command; name not verified against the DHO guide |
| `:MEASure:COUNter:{ENABle\|SOURce}` | Set / Query | The same counter as `:COUNter` | - | Measure > Counter | fork command; name not verified against the DHO guide |
| `:MEASure:COUNter:VALue` | Query | The reading of the same counter as `:COUNter` | - | Measure > Counter | fork command; name not verified against the DHO guide |

### Gate and edge settings

| Command | Set/Query | Parameters and range | Default | Menu equivalent | Notes |
| --- | --- | --- | --- | --- | --- |
| `:MEASure:GATing` | Set / Query | `SCREEN` follows the viewport; `NONE` means Full record. This gate is an OOS extension. | `NONE` | Measure > Gate | OOS extension |
| `:MEASure:REFS` | Set / Query | `10/90\|20/80` edge thresholds. | `10/90` | Measure levels > Refs | OOS extension |
| `:MEASure:TSETup` | Set / Query | Seconds, nonnegative: `SETHOLD` counts the clock edges whose setup or hold is shorter. | `0.000000E+00` | Measure > Tsetup | Rigol-compatible |
| `:MEASure:THOLd` | Set / Query | Seconds, nonnegative: `SETHOLD` counts the clock edges whose setup or hold is shorter. | `0.000000E+00` | Measure > Thold | Rigol-compatible |
| `:MEASure:SETup:MIN` | Set / Query | Global default low threshold in percent. Per-row overrides remain a separate UI feature. | `10` | Measurements > Low level | Rigol-style (command family of the DHO guide) |
| `:MEASure:SETup:MAX` | Set / Query | Global default high threshold in percent. | `90` | Measurements > High level | Rigol-style (command family of the DHO guide) |
| `:MEASure:SETup:PSA` | Set / Query | Phase source A or B, `CHANn\|Rn`; stock digital/Math roles are not implied. | `CHAN1` | Measurements > Source A / B (phase) | Rigol-style (command family of the DHO guide) |
| `:MEASure:SETup:PSB` | Set / Query | Phase source A or B, `CHANn\|Rn`; stock digital/Math roles are not implied. | `CHAN2` | Measurements > Source A / B (phase) | Rigol-style (command family of the DHO guide) |
| `:MEASure:SETup:DSA` | Set / Query | Delay source A or B, `CHANn\|Rn`. | `CHAN1` | Measurements > Source A / B (delay) | Rigol-style (command family of the DHO guide) |
| `:MEASure:SETup:DSB` | Set / Query | Delay source A or B, `CHANn\|Rn`. | `CHAN2` | Measurements > Source A / B (delay) | Rigol-style (command family of the DHO guide) |
| `:MEASure:BURSt:IDLE` | Set / Query | Burst idle interval in seconds. | `5.000000E-05` | Measure > Idle | Rigol-style (command family of the DHO guide) |
| `:MEASure:OUTSide` | Set / Query | `ABOVe\|BELow\|BOTH` outside-level measurement selection. | `ABOV` | Measure > Outside | Rigol-style (command family of the DHO guide) |
| `:MEASure:NPERiods` | Set / Query | Configured period count for relevant measurements. | `6` | Measure > N periods | Rigol-style (command family of the DHO guide) |
| `:MEASure:EDGes` | Set / Query | `CLOCk\|DATA` edge measurement mode. | `CLOC` | Measure > Edges | Rigol-style (command family of the DHO guide) |
| `:MEASure:INDicator` | Set / Query | Measurement labels; `:CURSor:MEASure:INDicator[?]` is an alias. | `0` | Measure > Labels on trace | Rigol-style (command family of the DHO guide) |

### Reference levels

Low, mid and high are percent or volts depending on `:MEASure:LEVel:TYPE`.

| Command | Set/Query | Parameters and range | Default | Menu equivalent | Notes |
| --- | --- | --- | --- | --- | --- |
| `:MEASure:LEVel:TYPE` | Set / Query | Reference levels as `PERCent` of the waveform or `VOLTs`. Query answers `PERC` or `VOLT`. | `PERC` | Measure levels > Level type | OOS extension |
| `:MEASure:LEVel:PRESet` | Set / Query | `10/90`, `20/80` or `CUSTom` (the Reference preset row). | `10/90` | Measure levels > Refs | OOS extension |
| `:MEASure:LEVel:LOW` | Set / Query | Reference level, percent or volts (by `:MEASure:LEVel:TYPE`); LOW stays below MID and MID below HIGH, and a value that breaks that is refused with `-224` naming the rule. | `10` | Measure levels > Low | OOS extension |
| `:MEASure:LEVel:MID` | Set / Query | Reference level, percent or volts (by `:MEASure:LEVel:TYPE`); LOW stays below MID and MID below HIGH, and a value that breaks that is refused with `-224` naming the rule. | `50` | Measure levels > Mid | OOS extension |
| `:MEASure:LEVel:HIGH` | Set / Query | Reference level, percent or volts (by `:MEASure:LEVel:TYPE`); LOW stays below MID and MID below HIGH, and a value that breaks that is refused with `-224` naming the rule. | `90` | Measure levels > High | OOS extension |
| `:MEASure:LEVel:HYSTeresis` | Set / Query | Hysteresis of the edge detection, percent or volts. | `5` | Measure levels > Hysteresis | OOS extension |
| `:MEASure:LEVel:BASEtop` | Set / Query | Base/top method: `AUTO`, `MINMax`, `MEAN`, `MODE`. | `AUTO` | Measure levels > Base / top | OOS extension |
| `:MEASure:LEVel:FALL:SEParate` | Set / Query | `ON` gives the falling edge its own levels. | `0` | Fall levels > Fall levels | OOS extension |
| `:MEASure:LEVel:FALL:LOW` | Set / Query | Falling-edge level, used when `:MEASure:LEVel:FALL:SEParate` is ON. | `10` | Fall levels > Fall low | OOS extension |
| `:MEASure:LEVel:FALL:MID` | Set / Query | Falling-edge level, used when `:MEASure:LEVel:FALL:SEParate` is ON. | `50` | Fall levels > Fall mid | OOS extension |
| `:MEASure:LEVel:FALL:HIGH` | Set / Query | Falling-edge level, used when `:MEASure:LEVel:FALL:SEParate` is ON. | `90` | Fall levels > Fall high | OOS extension |

### Statistics

Statistics count accepted observations. A stopped reference can have a valid current value with count 0 after a reset.

| Command | Set/Query | Parameters and range | Default | Menu equivalent | Notes |
| --- | --- | --- | --- | --- | --- |
| `:MEASure:STATistic:DISPlay` | Set / Query | Statistics summary visibility. Toggling it retains accumulated observations. | `0` | Statistics > Statistics | Rigol-style (command family of the DHO guide) |
| `:MEASure:STATistic:RESet` | Action | Central statistics reset, including catalog/deferred accounting. It does not create an acquisition. `:RUN`, `:STOP` and `:SINGle` keep the statistics; a change of a setting starts them again. | - | Measurements > Statistics | Rigol-style (command family of the DHO guide) |
| `:MEASure:STATistic:POPulation` | Set / Query | `CURRent` (the statistics of the shown acquisition run) or `ACCumulated`. A change resets the statistics. | `ACC` | Statistics > Population | OOS extension |
| `:MEASure:STATistic:SHOW` | Set / Query | Statistics columns: any of `SDEViation`, `MINimum`, `MAXimum` comma-separated, or `NONE`. | `SDEV,MIN,MAX` | Measurements > Statistics columns | OOS extension |
| `:MEASure:STATistic:ITEM` | Set / Query | `<item>[,source[,source]]` Set: add the readout and show statistics. Query `:MEASure:STATistic:ITEM? <field>,<item>[,source[,source]]` with field `MAXimum\|MINimum\|CURRent\|AVERages\|DEViation\|CNT` (`COUNt` alias). `CNT` counts frames for `VMAX`, `VMIN`, `VPP`, `VAVG`, `VRMS`, `ACRms` and `SDEViation`: they are measured on every acquired frame (not on frames shown as 3600 interpolated points, short time bases); of an envelope frame (above 1 M points, roll, scan) only `VMAX`, `VMIN` and `VPP` count. Every other item counts the records measured, a few a second, so its `CNT` is much smaller in the same run. A `MATH<n>` source reads the row that `:MEASure:ITEM <item>,MATH<n>` (or `:MEASure:SLOT<n>`) added on the math copy, and keeps its statistics like any row; a query for a measurement with no row says `-221` with the command that adds it (`MAXimum`, `MINimum`, `AVERages` and `DEViation`; `CURRent` and `CNT` need no row), never 9.9E37. | - | Measurements > Statistics | Rigol-compatible |

## Items

The canonical long spellings are accepted case-insensitively, as is the short form of the mixed-case spelling (for example `FREQ`, `RTIM`, `PWID`). The strip and readout print the canonical spelling. Aliases: `AMPLitude` = `VAMP`, `RMS` = `VRMS`, `CYCAmp` = `CAMP`, `CYCPP` = `CPP`, `UI` = `ESTUI`, `LINSLOPE` = `LSLO`, `LININT` = `LINT`, `L0` to `L3` = `PAM0` to `PAM3`, `ONES` = `BITS`. A word that is no item is refused with `-224` and its text names the nearest item (`MAX is not a measurement item, nearest VMAX`), or a few items when none is close.

### Standard measurement items

`VPP`, `VMAX`, `VMIN`, `VAVG`, `VRMS`, `VAMP`, `FREQUENCY`, `PERIOD`, `RTIME`, `FTIME`, `PWIDTH`, `PDUTY`, `NDUTY`, `NWIDTH`, `VTOP`, `VBASE`, `OVERSHOOT`, `PRESHOOT`, `HTIME`, `LTIME`, `BWIDTH`, `TOUTSIDE`, `NPERIODS`, `CAMP`, `CTOP`, `CBASE`, `CPP`, `CMAX`, `CMIN`, `VUPPER`, `VMID`, `VLOWER`, `CAVG`, `CRMS`, `ACRMS`, `SDEVIATION`, `AREA`, `CAREA`, `PPULSES`, `NPULSES`, `PEDGES`, `NEDGES`, `TVMAX`, `TVMIN`, `PSLEW`, `NSLEW`, `ESTUI`, `MEDIAN`, `MODE`, `LSLO`, `LINT`, `PAM0`, `PAM1`, `PAM2`, `PAM3`, `PSEP`, `BITS`, `PLLUI`, `UIWTD`, `FOLD`.

### Pair items

`RRDELAY`, `FFDELAY`, `RFDELAY`, `FRDELAY`, `RRPHASE`, `FFPHASE`, `RFPHASE`, `FRPHASE`, `RRSKEW`, `FFSKEW`, `RFSKEW`, `FRSKEW`, `SETUP`, `HOLD`, `SETHOLD`, `FSETUP`, `FHOLD`, `DSETUP`, `DHOLD`, `DSETHOLD`.

Setup and hold take source A as the data and B as the clock, as on the measurement page (the order of the stock setup/hold trigger, which names the data source `:TRIGger:SHOLd:DSRC` before the clock `CSRC`; the stock `:MEASure:ITEM` has no setup or hold item). `SETUP`/`HOLD` latch on rising clock edges, `FSETUP`/`FHOLD` on falling ones, and the `D` items on both, as a DDR strobe (DQS) does. A clock edge counts only when the data changed inside its own cycle: after the previous latching edge and within one typical edge spacing. Data that holds steady between strobe bursts adds no setup or hold. `SETHOLD`/`DSETHOLD` count the edges that break `:MEASure:TSETup`/`:MEASure:THOLd`.

### Catalogue rows

The six-tab catalogue's selected rows are exported by `:MEASure:STRip?` and `:MEASure:READout?` as `CAT<id>,A,B,C,D,value`, including unused stored role columns. Add and query them with `:MEASure:CATalog:ITEM`; the per-row settings card stays on the setup key `row_cfg`.

### Analysis item families

The other analyser pages have their own `:ITEM?` queries: [`:POWer:ITEM?`](power.md), `:SPECtrum:ITEM?` ([spectrum](spectrum.md)), `:MAGnetic:ITEM?`, `:INVerter:ITEM?`, `:DPT:ITEM?` ([power](power.md)), `:BANDwidth:ITEM?` ([bode](bode.md)) and `:EYE:ITEM?` ([eye](eye.md)). See [reference analysis](../reference-analysis.md) for sampling and physical alignment.

## Examples

One-shot measurements.

```text
:STOP
:MEASure:ITEM? VPP,CHAN1               -> 2.564586E+00
:MEASure:ITEM? FREQuency,CHAN1         -> 9.999857E+02
:MEASure:ITEM? VRMS,CHAN1              -> 1.765733E+00
```

Numbered slots: add first, read back by the number.

```text
:MEASure:CLEar
:MEASure:SLOT1 VPP,CHAN1               (a row M1 in the measurement table)
:MEASure:SLOT2 VRMS,CHAN3              (a row M2)
:MEASure:SLOT1?                        -> 2.564586E+00
:MEASure:SLOT2:ITEM?                   -> VRMS,CHAN3
:MEASure:SLOT5?                        -> -221,"Settings conflict; MEAS5 is empty: add a measurement with ..."
:MEASure:SLOT1:CLEar
```

Build a measurement strip and read it.

```text
:MEASure:CLEar
:MEASure:SOURce CHAN1
:MEASure:ITEM VPP
:MEASure:ITEM PERiod
:MEASure:STRip?                        -> VPP,CHAN1,2.564586E+00;PERIOD,CHAN1,1.000014E-03
```

Statistics.

```text
:MEASure:STATistic:DISPlay ON
:MEASure:STATistic:ITEM VPP,CHAN1
:MEASure:STATistic:ITEM? CURRent,VPP,CHAN1 -> 2.564586E+00
:MEASure:STATistic:RESet
```

Reference levels.

```text
:MEASure:LEVel:PRESet 20/80
:MEASure:LEVel:PRESet?                 -> 20/80
:MEASure:LEVel:BASEtop MEAN
:MEASure:LEVel:BASEtop?                -> MEAN
:MEASure:GATing SCREEN
:MEASure:GATing?                       -> SCREEN
```

