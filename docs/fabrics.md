# Fabric library, mass and stretch

In the inspector, select a piece and open **Fabric · weight and stretch**. Choose a preset, adjust its mass, thickness and extension, then **Apply fabric**. The default scope is the selected panel; **Apply to all panels** is explicit. Editing one panel detaches its shared material when necessary. Applied values participate in undo/redo and template/project JSON export.

The displayed panel/garment mass is the sum of lumped vertex masses from rest area × surface density; it excludes accessories, seam thread and the avatar. Changing fabric rebuilds masses, energies and solver caches while preserving compatible geometry and velocities. It does not remesh, change material UVs or overwrite the panel grain. This is an instantaneous parameter edit, not a mass-transfer experiment conserving momentum.

Each fabric records where its values came from in `provenance`: `preset` (chosen from the preset menu or `set_fabric`), `measured` (the fabric kit or `measure_fabric`; the measurements themselves plus hashes of them and of the fitted values. The stored values stay authoritative: nothing is refitted on open, and measurements that no longer match their hash only produce a warning) or `custom` (values typed into a fabric of unknown source). `edited` says, at save time, whether the values have changed since. Fabrics saved before this have none, and nothing is inferred for them. It does not affect the simulation or the saved drape. See [fcraft.md](fcraft.md#fabric-provenance-new-optional).

## Presets and evidence

**All elastic, shear and bending settings in this first library are authored approximations. None is a calibrated material model.** To calibrate your own fabric, measure it with the [fabric kit](fabric-kit.md) (Materials › Measure fabric…): weights, a ruler and a 41.5° card give a fabric fitted through the solver and kept in the library with its measurements. Mass and some thickness values come from specific measured specimens or a supplier specification. They are not universal values for a fibre family. In particular, woven cotton, jersey and elastane blends must be distinguished.

The MIT workbook was downloaded and read, including its README. Values below average its available specimens, then convert `oz/yd² × 33.905747` to g/m² and `in × 25.4` to mm. [Bouman et al., MIT Fabric Properties Dataset, ICCV 2013](https://people.csail.mit.edu/klbouman/pw/projects/materialproperties/dataset.html). Jersey mass comes from Gray Interlock in Table 1 of [Wang, O'Brien & Ramamoorthi, SIGGRAPH 2011](https://wanghmin.github.io/publication/wang-2011-dde/Wang-2011-DDE.pdf). Leather uses [PURLEDER Auto Nappa](https://purleder.com/en/our-leathers/autonappa); its 0.9–1.1 mm range is represented by 1 mm.

| Preset | Mass g/m² | Thickness mm | Source for mass/thickness | **Estimated** extension at 100 N/m, warp / weft |
|---|---:|---:|---|---:|
| Light woven cotton | 99.648 | 0.1905 | MIT #5 | 3 / 5 % |
| Cotton blend jersey | 187 | 0.6 | Wang Gray Interlock, 60% cotton / 40% polyester; thickness estimated | 15 / 35 % |
| Heavy woven wool | 384.580 | 1.1201 | MIT #6 | 6 / 9 % |
| Denim | 296.675 | 0.6096 | MIT #13, one specimen | 1.5 / 3 % |
| Heavy nappa leather | 750 | 1.0 | Supplier, leather goods/upholstery reference | 4 / 6 % |
| Light silk | 66.968 | 0.1270 | MIT #3 | 3 / 5 % |
| Linen | 151.787 | 0.2286 | MIT #8 | 2 / 3 % |
| Nylon ripstop | 58.516 | 0.0762 | MIT #25 | 4 / 6 % |
| Stretch knit / Lycra | 239.405 | 0.3810 | MIT #1 | 40 / 60 % |

The MIT beam bending measurements have units **lbf·in²**, not shell rigidity N·m. They have deliberately not been copied into `bend_warp/weft`: a compatible specimen-width/model conversion and validation are required. The source image also differs from the workbook in some entries; use the workbook for this library's mass/thickness. Leather directions represent two local material axes; leather has no woven warp/weft. Its approximation does not model hide-to-hide variation, plasticity or damage.

## What “stretch” means here

The control specifies engineering extension under **5 N on a 50 mm strip**, equivalent to nominal traction 100 N/m. It is a convenient, explicit comparison load, not a claim of compliance with a textile test standard. It is neither breaking elongation, a hard extension limit, nor an arbitrary solver multiplier.

`fabrics.rs` converts this extension into the membrane modulus using the **actual smoothed Green-strain law** in `energy.rs`. For stretch λ and Green strain e=(λ²−1)/2, nominal traction is dW/dλ. Solving for the modulus at the chosen λ ensures the UI matches the constitutive energy, including its compression transition. The inverse mapping displays imported coefficients without changing them. CPU tests compare the resulting traction against an independent finite difference of membrane energy.

Advanced controls expose shear in N/m and bending in µN·m. Density is stored in kg/m² (`FabricProperties.density`), thickness in metres. Material thickness does **not** automatically modify the OGC contact radius; these are different parameters. Presets preserve the current compression law. They do not add yarn physics, hysteresis, friction or a knit-specific constitutive model. Stiff materials can require more iterations for accurate deformation; eight iterations is not a convergence guarantee.

## Friction against the skin (26 December 2026)

The solver's friction is lagged, smoothed Coulomb friction (`src/vbd/friction.rs`: the IPC potential, a
contact's normal force frozen over the step, sticking under 1 mm/s of slip); the editor and the tests
use one scene coefficient, 0.3 (`vbd::EDITOR_FRICTION`), and a fabric may carry its own
(`FabricProperties.friction`; none of the presets does). Three measurements of fabric on skin were read
when a strapless bra slid down the mannequin (see [garment-spec.md](garment-spec.md#lingerie-the-underwired-bra-26-december-2026)):

- Inoue, *Surface Friction Properties of Fabrics and Human Skin* (in *New Tribological Ways*, InTech
  2011, CC BY-NC-SA): on the KES-SE tester (a 1 cm² wire contactor under 0.5 N) fabrics measure MIU
  0.10–0.27 (nylon filament 0.10, cotton 0.16, wool 0.17, acrylic 0.21; a cotton rib knit 0.16, a plain
  cotton knit 0.27, a cotton/PET plain weave 0.13, a cotton twill 0.23) and the skin of 26 subjects
  0.42 ± 0.19; skin-on-fabric friction followed the skin's moisture more than the fabric's own MIU.
- Tyurin, Getmantseva, Tashpulatov and Andreeva, *Study of friction in the "textile-human" system for
  the ergonomic design of sustainable functional clothing* (E3S Web of Conferences 420, 09014, 2023,
  CC BY 4.0): a cotton tricot knit (146 g/m², 0.75 mm) stretched 22 % round skin-like silicone
  prototypes of a thigh (Shore A 15), dry, gives dynamic coefficients of 0.13–0.46 on a cylinder and
  0.22–0.63 on a hyperboloid, rising with speed and falling with the wrap angle; at the slowest speed
  and a half turn, 0.37 and 0.57.
- Ezazshahabi, Latifi and Amani Tehran, *Analysis of Frictional Behavior of Woven Fabrics by a
  Multi-directional Tactile Sensing Mechanism* (Journal of Engineered Fibers and Fabrics 10(3), 2015):
  polyester/cotton wovens rubbed on sheep skin under 5 g/cm², reported as a frictional energy by
  direction rather than a coefficient; friction rises with weft density, a 3/1 twill is lowest.

Read together: a knit on dry skin lies around 0.3–0.6, the scene's 0.3 at the low end; the number is
not a property of the fabric alone (skin moisture, pressure, speed and the surface's curvature all move
it), so no preset was given a coefficient of its own on this evidence. What the measurements changed
is understanding, not code: friction in the solver is real, but it can only hold what the contact
pressure allows, and on a rigid avatar that pressure comes from the garment's own tension alone.

## Research read for this pass

- [Wang et al., 2011](https://wanghmin.github.io/publication/wang-2011-dde/): inspected the paper, its measured specimen table and nonlinear/anisotropic modeling discussion. A future calibrated library should fit multi-direction force–extension curves to our law or add a compatible data-driven law. Its complete parameter model is not implemented here.
- [Bouman et al., 2013](https://people.csail.mit.edu/klbouman/pw/projects/materialproperties/dataset.html): read the physical-measurement README, spreadsheet and specimen identification table. Supplies specimen mass/thickness references; no tensile curves in this workbook.
- [Fabric-101 / Learnable Persistent Wrinkle Formation, September 2026](https://arxiv.org/abs/2609.13707): read the abstract and [official repository](https://github.com/GongDeshan/Fabric_101_for_Wrinkles). It studies cyclic elastic, frictional and plastic behavior. At inspection on 2026-10-14 the README still marked the complete dataset/code release as coming soon. No claim of importing its parameters or reproducing its results.
- [UK Hide nappa specification](https://www.ukhide.co.uk/wp-content/uploads/2017/05/Auto-Full-Grain-Nappa-technical-specifications.pdf): the 35–70% figure is **breaking elongation**. It was not used as recoverable stretch at our reference load.

Implementation: `src/fabrics.rs` (pure CPU library and load conversion), `authoring::Command::Fabric` (atomic assignment), `src/atelier/fabrics_ui.rs` (controls). No file-format version bump or changes to existing default materials. Custom numerical properties remain serializable independently of the built-in list.
