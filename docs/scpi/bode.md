# Bode and bandwidth test

The frequency-response sweep (loop gain, PSRR, impedance) driven by the built-in generator (S models) or by the external generator of the Ext generator page ([extgen.md](extgen.md)), and the step-response bandwidth estimate. With the built-in generator and the same channel as input and output, the gain is against the set amplitude and there is no phase: the phase of every point reads `NaN`. `:BODE:RUN` can control the configured generator and the acquisition. Estimator limits apply to the bandwidth figures.

Menu location: Bode (view, Mode, Start / stop frequency, Points, Amplitude, Input, Output, Generator, Free sweep, Start / stop) and Bandwidth test (View, Source, Signal frequency, Bins per period).

Part of the [SCPI reference](README.md).

## Commands

### Bode

| Command | Set/Query | Parameters and range | Default | Menu equivalent | Notes |
| --- | --- | --- | --- | --- | --- |
| `:BODE:STARt` | Set / Query | Hz. Range 1e-3 to 1e9. | `1.000000E+02` | Bode > Start freq | OOS extension |
| `:BODE:STOP` | Set / Query | Hz. Range 1e-3 to 1e9. | `1.000000E+06` | Bode > Stop freq | OOS extension |
| `:BODE:POINts` | Set / Query | Points, 5 to 200. Range 5 to 200. | `40` | Bode > Points | OOS extension |
| `:BODE:AMPLitude` | Set / Query | Volts peak to peak. Range 0.01 to 20.0. | `1.000000E+00` | Bode > Amplitude | OOS extension. The menu steps by 10 mV up to 100 mV and by 50 mV above, and shows it in Vpp or Vrms (Amp unit); the command takes and answers Vpp. |
| `:BODE:INPut` | Set / Query | Source `CHANn` or `CHn` (`CHAN1` and `CH1` are the same; the query answers `CH1`); the input is `OFF`-able on the free sweep. | `CH1` | Bode > Input (ref) | OOS extension |
| `:BODE:OUTPut` | Set / Query | Source `CHANn` or `CHn` (the query answers `CHn`); the input is `OFF`-able on the free sweep. | `CH2` | Bode > Output | OOS extension |
| `:BODE:SWEep:TIME` | Set / Query | Seconds. Range 1e-3 to 500.0. | `1.000000E+00` | Bode > Free sweep: time | OOS extension |
| `:BODE:SWEep:LOG` | Set / Query | `LIN`, `LOG`. | `LOG` | Bode > log | OOS extension |
| `:BODE:SYNC:SOURce` | Set / Query | Channel `CHANn` or `CHn` (the query answers `CHn`) | `CH4` | Bode > Sync | OOS extension |
| `:BODE:SYNC:EDGE` | Set / Query | `RISING`, `FALLING`. | `RISING` | Bode > Sync | OOS extension |
| `:BODE:SYNC:LEVel` | Set / Query | Volts. Range -1e3 to 1e3. | `1.000000E+00` | Bode > Sync | OOS extension |
| `:BODE:REFLevel` | Set / Query | DBV Range -300.0 to 300.0. | `0.000000E+00` | Bode > Ref level | OOS extension |
| `:BODE:RUN` | Set / Query | Start / stop the sweep; the query answers whether it runs | `0` | Bode > Start / Stop | OOS extension |
| `:BODE:UNIT` | Set / Query | `DB\|RATio`: the gain of the plot, the cursor and the title in dB or as Vout/Vin; `:BODE:DATA?` and the CSV keep what the mode stores. | `DB` | Bode > Gain unit | OOS extension |
| `:BODE:MODE` | Set / Query | `LOOP\|PSRR\|IMPedance`; the query answers `LOOP`, `PSRR` or `IMP`. | `LOOP` | Bode > Mode (loop / PSRR / impedance) | OOS extension |
| `:BODE:DATA` | Query | The sweep result as text. | - | Bode > Read sweep data | OOS extension |
| `:BODE:GENerator` | Set / Query | `"ip:port"` Generator address, one word without blanks, or `usb`. | `192.168.1.100:5555` | Ext generator > Connection and Address | OOS extension. The same settings as `:EXTGen:LINK` and `:EXTGen:ADDRess`. |

### Bode figures

| Command | Set/Query | Parameters and range | Default | Menu equivalent | Notes | What it does | See also |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `:BODE:ITEM` | Query | `<item>` `START`, `END`, `PEAK`, `PEAKF`, `FC`, `PM`, `PMF`, `GM`, `GMF`. Gains in dB (an impedance sweep's Vout/Vin in dB too) and frequencies in Hz, whatever `:BODE:UNIT` shows; they are read off the points on the page, so off those so far while a sweep runs. `START` and `END` are the gain at the lowest and the highest frequency. `PEAK` is the highest gain above `START` (0 when nothing rises above it) and `PEAKF` where it is. `FC` is the frequency at which the gain, after the peak, first falls 3.01 dB below `START`, interpolated on log frequency; a high-pass has none. `PM` (degrees) and `GM` (dB) are the phase and gain margin of an open loop, `PMF` and `GMF` where they are, in the Loop mode only. `9.9E37` when the sweep has no such figure (no points yet, the gain never falls by 3 dB, no crossing); an unknown item is error -224. | - | - | OOS extension | Reads a number off the Bode sweep on the page: the -3 dB corner frequency, the gain at both ends of the sweep, the peak above the start, and the phase and gain margin of a loop. | `:BODE:DATA`, `:BODE:RUN`, `:BODE:MODE` |

### Bandwidth test

| Command | Set/Query | Parameters and range | Default | Menu equivalent | Notes |
| --- | --- | --- | --- | --- | --- |
| `:BANDwidth:STATe` | Set / Query | The bandwidth test view (also `:VIEW BWTest`) | `0` | Bandwidth test > View | OOS extension |
| `:BANDwidth:SOURce` | Set / Query | Channel. | `CHAN1` | Bandwidth test > Source | OOS extension |
| `:BANDwidth:FREQuency` | Set / Query | Hz; 0 is auto, else the nearest hint of the menu. | `0.000000E+00` | Bandwidth test > Signal freq | OOS extension |
| `:BANDwidth:BINS` | Set / Query | Bins per period (nearest step). | `2000` | Bandwidth test > Bins / period | OOS extension |
| `:BANDwidth:ITEM` | Query | `<item>[,source]` `RISE`, `BW`, `OVER`. The answer of the page while it shows that channel, else the same fold of the record shown; `9.9E37` when the page shows no numbers (not one edge per period, an edge under 3 picture steps, a signal locked to the sample clock). Estimator limits apply. | - | Bandwidth test > Read rise / BW / overshoot estimate | OOS extension |

## Examples

Sweep range and mode.

```text
:BODE:MODE LOOP
:BODE:STARt 100
:BODE:STOP 1e6
:BODE:POINts 50
:BODE:AMPLitude 0.1
:BODE:STARt?                           -> 1.000000E+02
:BODE:MODE?                            -> LOOP
```

Bandwidth step test.

```text
:BANDwidth:SOURce CHAN1
:BANDwidth:FREQuency 0
:BANDwidth:BINS 16
:BANDwidth:STATe ON
:BANDwidth:SOURce?                     -> CHAN1
:VIEW?                                 -> BWTEST
```

