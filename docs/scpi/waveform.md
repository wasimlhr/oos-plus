# Waveform transfer

Read waveform points and their scaling over SCPI. `:WAVeform:SOURce` selects the source for transfer and does not select the acquisition trigger. For a channel, NORMal reads the interpolated display record and RAW the retained native memory. When stopped, RAW is every sample of the stored record or nothing: after a STOP the scope reads the whole record again from its memory (a Normal acquisition up to 128 MiB of samples over the channels on, `docs/fork/stop-exact.md`), and `*OPC?` after `:STOP` answers once that record is in place; a `:WAVeform` query of a channel's memory sent before it (RAW, or MAXimum while stopped) waits for it as well, so every page of one stopped acquisition comes from the same record. When the record of the STOP holds only a part of the memory (a deeper record, Peak, High res, Average, the logic channels, or a read that did not come within 10 s), RAW reads nothing: `:WAVeform:POINts?` answers 0, `:WAVeform:DATA?` and `:WAVeform:PREamble?` queue -221 ("the record of N points was read as ..."), and MAXimum reads what is kept (the raw window of the STOP or the screen record), never the screen record in RAW's place. The HTTP adapter and other immediate callers cannot wait: while the record is still being read they get -230 and 0 points. While running, RAW reads the newest record as it was read (a window of a deep record at short time bases); a reference uses its native arrays in all three modes. NORMal is the screen record (3600 points over the screen width: 139 ns apart at 50 us/div), whatever the memory depth; for the memory itself select `RAW` (or `MAXimum` while stopped), read `:WAVeform:POINts?` and `:WAVeform:XINCrement?` for the page, and take it in pages with `:WAVeform:STARt`/`:STOP` (every page of a 100 kpt memory answers in BYTE, WORD and ASCii, running or stopped; host and unit 2026-11-23, no case stayed silent). Do not assume `:ACQuire:SRATe?` describes a reference: read its preamble.

Menu location: none (data transfer); Display and layout > Screenshot for `:DISPlay:DATA?` (see [display](display.md)).

Part of the [SCPI reference](README.md).

## Commands

| Command | Set/Query | Parameters and range | Default | Menu equivalent | Notes |
| --- | --- | --- | --- | --- | --- |
| `:WAVeform:SOURce` | Set / Query | Select `CHANn\|Rn\|MATHn` for transfer; does not select the acquisition trigger. A math channel is read as its whole computed record in every mode; an FFT, a channel that is off and a math channel that is off have no record (`:WAVeform:DATA?` of a channel that is off is -221, unless it was switched off after a Stop and the record shown still has its samples). | `CHAN1` | none (data transfer) | Rigol-compatible |
| `:WAVeform:MODE` | Set / Query | `NORMal\|MAXimum\|RAW`. MAX uses the CH screen while running and native memory while stopped. RAW while stopped is the whole stored record or -221 with 0 points, never a part of it. | `NORM` | none (data transfer) | Rigol-compatible |
| `:WAVeform:FORMat` | Set / Query | `BYTE\|WORD\|ASCii`. Invalid formats are rejected without changing the selection. | `BYTE` | none (data transfer) | Rigol-compatible |
| `:WAVeform:STARt` | Set / Query | One-based inclusive start of the transfer page. Setting either bound keeps start <= stop. | `1` | none (data transfer) | Rigol-compatible |
| `:WAVeform:STOP` | Set / Query | One-based inclusive end of the transfer page; default through the last available point. A stop beyond the record reads through its last point, and the query answers that point. | `3600` | none (data transfer) | Rigol-compatible |
| `:WAVeform:POINts` | Set / Query | Query actual points in the page; set the requested count starting at STARt. Pages clip at the available data boundary. | `3600` | none (data transfer) | Rigol-compatible |
| `:WAVeform:PREamble` | Query | Ten comma-separated fields listed below. | - | none (data transfer) | Rigol-compatible |
| `:WAVeform:XINCrement` | Query | Field 5 of the preamble: seconds between two points. | - | none (data transfer) | Rigol-compatible |
| `:WAVeform:XORigin` | Query | Field 6: the time of the first point of the page. | - | none (data transfer) | Rigol-compatible |
| `:WAVeform:XREFerence` | Query | Field 7. | `0` | none (data transfer) | Rigol-compatible |
| `:WAVeform:YINCrement` | Query | Field 8: volts per code. | - | none (data transfer) | Rigol-compatible |
| `:WAVeform:YORigin` | Query | Field 9. | - | none (data transfer) | Rigol-compatible |
| `:WAVeform:YREFerence` | Query | Field 10. | - | none (data transfer) | Rigol-compatible |
| `:WAVeform:DATA` | Query | IEEE definite-length binary block; ASCII format also uses a block. | - | none (data transfer) | Rigol-compatible |

## Preamble and formats

`:WAVeform:PREamble?` returns ten comma-separated fields:

```text
format,type,points,count,xincrement,xorigin,xreference,yincrement,yorigin,yreference
```

`format` is 0 BYTE, 1 WORD, 2 ASCII; `type` is the selected mode (0 NORM, 1 MAX, 2 RAW); `count` is 1. Integer data converts as

```text
time[k]  = (k - xreference) * xincrement + xorigin
volts[k] = (code[k] - yorigin - yreference) * yincrement
```

BYTE is unsigned 8-bit. WORD is unsigned **little-endian** 16-bit, an explicit OOS wire policy (Rigol does not specify the byte order, so this is not a verified Rigol claim). ASCII is comma-separated volts in seven-significant-digit scientific notation; do not scale it again. `:WAVeform:DATA?` returns an IEEE definite-length block `#<N><N digits of length><payload>` followed by a newline: read the announced length, never split on newlines inside a payload. Pages whose worst-case encoded size exceeds 64 MiB are refused with -223. Stop acquisition first when metadata and data must match.

A minimal Python reader is in the [README](README.md#reading-a-waveform-in-python).

## Examples

Read the preamble of a stopped channel.

```text
:STOP
:WAVeform:SOURce CHAN1
:WAVeform:MODE NORMal
:WAVeform:FORMat BYTE
:WAVeform:STARt 1
:WAVeform:STOP 100
:WAVeform:POINts?                      -> 100
:WAVeform:PREamble?                    -> 0,0,100,1,5.555555E-07,-1.000000E-03,0,3.200000E-02,-47,128
```

Choose a reference and word format.

```text
:WAVeform:SOURce R1
:WAVeform:SOURce?                      -> R1
:WAVeform:FORMat WORD
:WAVeform:FORMat?                      -> WORD
```

