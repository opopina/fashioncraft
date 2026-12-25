# TODO (Windows box / tomorrow): re-decompile the hollow method bodies

> **DONE (2026-12-25).** Recovered with ILSpy single-type mode + raw `ildasm` IL and committed to
> `PatternMagicII-RE/_decompile_fixes/` (`*.cs` + `il/*.il`). All four blockers plus the geometry/
> serialization siblings came through. The grading chain is now wired into `crates/pd2/src/walk.rs`
> (`FLPartsMeasureGp`/`FLMeasure2Gp`/`FLData`/`PartsShift`/`MinorInfo`/`SwitchData`), and the
> `ACS-Blouse` walk advanced from ~@15,356 to the first part graphic (~@45,649). The remaining work
> is the part/`SizeLayer` graphic-structure pass — see `piece-schema.md` "Wall 2". The notes below
> are kept for provenance.

## What's wrong (and what's *not*)

A handful of methods in the recovered C# came through as empty with an
`ICSharpCode.Decompiler.DecompilerException: ... NullReferenceException` comment instead of code.

**This is NOT a CrackProof/encryption problem.** The force-JIT pass (`rpc.exports.forcejit('*')`)
decrypted every method's IL, so the bodies are present in the rebuilt assemblies — the failure
signature here is a *decompiler* crash (dnSpy / ICSharpCode.Decompiler choking while lowering that
specific IL to C#), not the `"Invalid method header 0x00"` you get for still-encrypted IL. So no new
runtime capture is needed. The fix is to point a **different tool** at the **already-rebuilt DLLs**.

## The job

Run against the rebuilt assemblies (the `…\PatternMagicII-RE\recovered_all\` DLLs, NOT the
shipped/encrypted ones). Two interchangeable approaches:

1. **A different C# decompiler** — ILSpy's CLI usually succeeds where dnSpy's optimizer fails:
   ```
   dotnet tool install -g ilspycmd
   ilspycmd recovered_all\Graphic.dll -t ACS.Milan.Graphic.GPointItem
   ilspycmd recovered_all\Graphic.dll -t ACS.Milan.Graphic.FLPartsMeasureGp
   ```
   (Also worth a try: a newer dnSpyEx build, or JetBrains dotPeek / `dotnet-ildasm`.)
2. **Raw IL** — if the C# decompiler still crashes, dump the IL and read it directly:
   ```
   ikdasm recovered_all\Graphic.dll    (or:  ildasm /text,  monodis)
   ```
   The `ReadSelf` methods are short and linear (reflection block → counts → loops), so IL is enough
   to recover the exact record sequence.

## The methods that are actually blocking the native `.pd2` extractor

All in `Graphic.dll` (namespace `ACS.Milan.Graphic`), in the **grading-planning subtree**
(`PlanningManage → ItemManage → …`). The walker reaches these and needs their exact `ReadSelf` order:

| Class | Why it's needed |
|---|---|
| `GPointItem` | per-grade-point shift dicts — *provisionally recovered* from the byte pattern (block + 2× `[u16 count][u16,f64]` dicts); confirm against the real IL |
| `ItemInfo` | *provisionally recovered* (DBA block + `u16 count` + named blocks); confirm |
| `FLPartsMeasureGp` | **blocker** — no clean byte pattern; its `ReadSelf`/`WriteSelf`/`ReadBinaryNoType` all failed; needs the IL |
| `FLMeasure2Gp` | nested inside `FLPartsMeasureGp` (buiCode `short[]` + `Dict<ushort, FLMeasuredData>`); needs the IL |

(Independent of the extractor, these geometry/serialization methods also came through hollow and were
reconstructed from their read/write siblings — re-grab them too for certainty: `MFPoint`’s
tag-prefixed `GetByteArrayLength()`/`GetByteArray`, `DBBinaryAccess.GetByteArray`,
`AbstractFormatter.PutBytes(out MFPoint[])`, `PutBytes(out MLColor)`.)

## After recovering them

1. Drop the recovered method bodies into the `PatternMagicII-RE` C# tree (replace the exception
   stubs), or hand me the IL/C# for just those methods.
2. I finish `crates/pd2/src/walk.rs`: wire `FLPartsMeasureGp`/`FLMeasure2Gp`, then the remaining
   `plotRect`/`PartsBoxManager` guards and the **3D-body sub-schemas** (`XM2DBodyParameter` et al. —
   the other populated branch, hit on `CAD.PMModel`), and reach the pieces.

Until then, use the **DXF-AAMA** path for geometry (`dxf-import.md`) — it already works.

## Pipeline reference

- Rebuilt DLLs: `…\PatternMagicII-RE\recovered_all\`.
- Capture/rebuild scripts: `…\PatternMagicII-RE\vm-setup\` (`Spawn.exe`, `il_dump.js`, `FJP3.dll`,
  `reinject.py`). You only need these if a *different* method turns out to be genuinely
  encrypted/hollow (force-JIT missed) — not the case for the four above.
