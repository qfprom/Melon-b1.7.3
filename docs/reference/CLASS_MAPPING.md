# Class Mapping (Beta 1.7.3 -> Rust)

Early notes from 2026-12-15, with guesses. The current ledger is [`port_ledger.tsv`](../port_ledger.tsv).

Look up and add classes only as a chunk needs them. No full sweep. Entries below are [REPORTED]; role guesses are hypotheses.

## Status legend
`NOT REVIEWED`, `INDEXED`, `INVESTIGATING`, `SPECIFIED`, `IMPLEMENTING`, `IMPLEMENTED`, `TESTING`, `VERIFIED`, `BLOCKED`, `NOT APPLICABLE`

## Current state (2026-12-15)
- **Inventory:** complete for the reference client JAR (747 classes). See `CLASS_INVENTORY.md`.
- **Mappings:** none implemented/verified yet (signature-level indexing started).
- **Priority next:** expand from `Minecraft` field types (`fd`,`dc`,`da`,`gr`,`px`,`dn`,`ob`,`ji`,`ls`,`mk`,`gs`,`nb`, etc.) and string-seeded candidates to identify world/chunk/entity/packet/NBT classes.

## Mapping table (initial seed)

| Reference class | Role (hypothesis/evidence) | Rust destination | Status | Evidence / notes |
|---|---|---|---|---|
| `net.minecraft.client.Minecraft` | Client entry/game loop owner (name+signature evidence) | `crates/client` (TBD) | INVESTIGATING | `javap` shows abstract Runnable with `main`, `run`, tick/render/input methods, world/player/screen/settings/session fields; behavior not mapped yet |
| `net.minecraft.client.MinecraftApplet` | Applet launcher wrapper (name+signature evidence) | N/A or `crates/client` compat stub (TBD) | INDEXED | Signature extracted; low priority for desktop Rust port |
| `net.minecraft.isom.IsomPreviewApplet` | Isometric preview (name+signature evidence) | TBD | INDEXED | Signature extracted; low priority |
| `com.jcraft.*` / `paulscode.sound.*` | Bundled audio libs | Replace with Rust audio stack (TBD) | NOT APPLICABLE (direct port) | Keep behavioral parity for sound outcomes; do not port libs line-by-line |

## Default-package obfuscated classes
All 675 default-package classes are currently **NOT REVIEWED**. They will be mapped in dependency-aware batches. The mapping table will be expanded as classes are identified (by signatures, constants, string refs, usage).

## Signature-derived seed notes (2026-12-15)

From `net.minecraft.client.Minecraft` (javap, private):
- `public abstract class net.minecraft.client.Minecraft implements java.lang.Runnable`
- Has `main(String[])`, `run()`, display/init/tick methods (`a()`, `e()`, `k()`, `j()` etc.), and world-load methods (`a(fd, String, gs)`, `a(fd)`, `a(fd, String)`).
- Field-type candidates worth chasing next: `fd` (world-like), `dc` (player/entity-like), `da` (screen/gui), `gr` (render global), `px` (game settings), `dn` (session), `ob` (timer), `ji` (texture/render engine), `ls` (player controller), `mk` (font renderer), `cz`/`nb` (minecraft dir/data), `gs` (world metadata/progress).

These are hypotheses from signatures/naming context only; they must be confirmed before being marked DOCUMENTED/VERIFIED.

## Minecraft-referenced obfuscated class signatures (2026-12-15, hypothesis-level)

Source: `javap -private` signatures in `docs/reference/index/signatures/*.txt` (generated). Roles are hypotheses from signatures/field context only; not verified behavior.

| Class | Decl / extends | Fields | Methods | Role hypothesis | Status |
|---|---|---:|---:|---|---|
| `ob` | `public class ob {` | 2 | 19 | Timer/tick accumulator candidate (used by Minecraft as `ob c`) | INDEXED |
| `cx` | `public class cx {` | 1 | 2 | OS/side enum-like helper candidate (`a(String)` returns `cx`) | INDEXED |
| `py` | `public class py {` | 10 | 2 | Network/session helper candidate (used by Minecraft as `T`) | INDEXED |
| `fd` | `public class fd implements xp {` | 44 | 154 | World/level candidate (very large API, implements `xp`, has Random/byte arrays/entity lists) | INDEXED |
| `n` | `public class n implements pm {` | 46 | 34 | Player/command sender related candidate (implements `pm`) | INDEXED |
| `dc` | `public class dc extends gs {` | 5 | 25 | Client player entity candidate (`extends gs`, used as `h`) | INDEXED |
| `ls` | `public abstract class ls extends sn {` | 53 | 58 | EntityLiving base candidate (`abstract extends sn`, many motion/combat fields) | INDEXED |
| `dn` | `public class dn {` | 4 | 9 | Session/user candidate (username/session/token-like strings) | INDEXED |
| `gr` | `public class gr {` | 4 | 1 | Render global/world renderer candidate (small surface in signature; needs deeper inspection) | INDEXED |
| `ji` | `public class ji {` | 13 | 20 | Texture/render engine candidate | INDEXED |
| `sj` | `public class sj {` | 4 | 7 | Sound manager candidate (field name `q` in Minecraft) | INDEXED |
| `da` | `public class da extends ub {` | 8 | 20 | GuiScreen candidate (`extends ub`) | INDEXED |
| `mk` | `public class mk implements yb {` | 5 | 6 | Font renderer candidate (used as font field `s`) | INDEXED |
| `px` | `public class px {` | 39 | 17 | Game settings/options candidate (many primitive fields) | INDEXED |
| `cz` | `public class cz extends java.lang.Thread {` | 3 | 7 | Background thread / resource download candidate (`extends Thread`, file/io) | INDEXED |
| `vu` | `public class vu extends ub {` | 9 | 5 | GUI/overlay screen candidate (`extends ub`) | INDEXED |
| `uq` | `public class uq extends ub {` | 11 | 11 | GUI screen candidate (`extends ub`, random) | INDEXED |
| `fh` | `public class fh extends ko {` | 12 | 7 | Player controller/movement helper candidate (`extends ko`) | INDEXED |
| `vf` | `public class vf {` | 7 | 2 | In-game HUD/UI helper candidate | INDEXED |
| `kv` | `public class kv {` | 40 | 13 | Achievement/stat manager candidate (file/io) | INDEXED |
| `yo` | `public class yo {` | 9 | 13 | World storage/save handler candidate (file/io/random) | INDEXED |
| `vy` | `public class vy {` | 5 | 4 | OpenGL/display helper candidate (LWJGL references) | INDEXED |
| `ik` | `public class ik {` | 7 | 4 | Resource/helper candidate (file/io) | INDEXED |
| `nl` | `public interface nl {` | 0 | 9 | Progress/loading callback interface candidate (`IProgressUpdate`-like) | INDEXED |
| `xi` | `public class xi {` | 4 | 15 | World metadata/storage helper candidate (file/io) | INDEXED |
| `vs` | `public class vs extends aw {` | 5 | 2 | OS/enum helper candidate (`extends aw`) | INDEXED |
| `cg` | `public class cg extends aw {` | 4 | 2 | OS/enum helper candidate (`extends aw`) | INDEXED |
| `nb` | `public class nb extends ti {` | 8 | 51 | World provider/dimension/helper candidate (`extends ti`, many world-related methods) | INDEXED |
| `gs` | `public abstract class gs extends ls {` | 32 | 67 | Entity base candidate (`abstract extends ls`, used widely for entity/player) | INDEXED |
| `mh` | `public class mh {` | 2 | 1 | Crash report / unexpected throwable wrapper candidate | INDEXED |
| `pd` | `public final class pd extends java.lang.Enum {` | 6 | 3 | Enum candidate (difficulty/game type/etc., `extends Enum`) | INDEXED |

## NBT/IO/packet cluster (2026-12-15, signature evidence)

Source: `javap -private` signatures.

| Class | Evidence (signature) | Role hypothesis | Status |
|---|---|---|---|
| `as` | `a(InputStream):nu`, `a(nu,OutputStream)`, `a(DataInput):nu`, `a(nu,DataOutput)` | NBT IO / CompressedStreamTools candidate | INVESTIGATING |
| `nu` | `extends ij`; typed getters/setters (`a(String,byte/int/long/float/double/String/byte[]/nu/boolean)`, `c..m` readers), `a(DataOutput)`, `a(DataInput)`, holds `Map` | NBTTagCompound (id 10, confirmed by factory switch) | INVESTIGATING |
| `ij` | abstract base; `a()` type id, `a(DataInput/Output)` payload, static `b(DataInput)` reads id+name+payload, static `a(ij,DataOutput)` writes, static factory `a(byte)` switch 0..10 | NBTBase (confirmed by signature+bytecode switch) | INVESTIGATING |
| `lh` | extends `ij`, no payload field | TagEnd (id 0, confirmed) | INVESTIGATING |
| `qp` | extends `ij`, byte payload | TagByte (id 1, confirmed) | INVESTIGATING |
| `ul` | extends `ij`, short payload | TagShort (id 2, confirmed) | INVESTIGATING |
| `pp` | extends `ij`, int payload | TagInt (id 3, confirmed) | INVESTIGATING |
| `mi` | extends `ij`, long payload | TagLong (id 4, confirmed) | INVESTIGATING |
| `p` | extends `ij`, float payload | TagFloat (id 5, confirmed) | INVESTIGATING |
| `sz` | extends `ij`, double payload | TagDouble (id 6, confirmed) | INVESTIGATING |
| `hn` | extends `ij`, byte[] payload | TagByteArray (id 7, confirmed) | INVESTIGATING |
| `xb` | extends `ij`, String payload | TagString (id 8, confirmed) | INVESTIGATING |
| `sp` | extends `ij`, List + element type byte | NBTTagList (id 9, confirmed) | INVESTIGATING |
| `ki` | static packet registry maps/id sets, `a(int)`, `a(DataInputStream,boolean)`, `a(ki,DataOutputStream)`, read/write UTF string helpers, abstract `a(DataInputStream)`, `a(DataOutputStream)`, `a(ti)`, `a()` size; static init registers 57 packet IDs (see `docs/reference/index/packet_registry.json`) | Packet base (registry confirmed by bytecode) | INVESTIGATING |
| `a` | `extends ki`; fields `int a,b,c`; read/write/handle/size | Packet (3-int payload) candidate (id 7 per registry) | INDEXED |
| `lz` | extends `ki`; no fields; empty read/write | KeepAlive packet (id 0, verified) | INVESTIGATING |
| `nz` | extends `ki`; int,String,long,byte; read order int, UTF(16), long, byte | Login packet (id 1, verified by bytecode) | INVESTIGATING |
| `mp` | extends `ki`; String; UTF(32) | Handshake packet (id 2, verified) | INVESTIGATING |
| `pe` | extends `ki`; String; UTF(119) | Chat packet (id 3, verified) | INVESTIGATING |
| `hg` | extends `ki`; long | TimeUpdate packet (id 4, verified) | INVESTIGATING |
| `rc` | extends `ki`; int,int,int | SpawnPosition packet (id 6, verified) | INVESTIGATING |
| `eu` | extends `ki`; short read/written into int field | UpdateHealth packet (id 8, verified) | INVESTIGATING |
| `ox` | extends `ki`; byte | Respawn packet (id 9, verified) | INVESTIGATING |
| `ig` | extends `ki`; double a,b,c,d float e,f bool g,h,i; read/write only `g` (onGround) | Player/flying base packet (id 10, verified) | INVESTIGATING |
| `af` | extends `ig`; reads/writes x,y,stance,z then super | PlayerPosition packet (id 11, verified) | INVESTIGATING |
| `vh` | extends `ig`; reads/writes yaw,pitch then super | PlayerLook packet (id 12, verified) | INVESTIGATING |
| `ev` | extends `ig`; reads/writes x,y,stance,z,yaw,pitch then super | PlayerPositionLook packet (id 13, verified) | INVESTIGATING |
| `yr` | extends `ki`; String; UTF(100) | Disconnect/kick packet (id 255, verified) | INVESTIGATING |
| `pf` | socket/DataInputStream/DataOutputStream, packet queues, threads, `a(ki)` send, static counters/object | NetworkManager candidate | INVESTIGATING |
| `ti` | packet handler type used by `ki.a(ti)` | NetHandler candidate | INDEXED |
| `fm` | implements `wt`; has `level.dat`/`session.lock` strings (index), file fields, `a(ei,...)` save/load-like methods | SaveHandler/ISaveFormat candidate | INVESTIGATING |
| `qj` | InflaterInputStream/DeflaterOutputStream/ByteArrayInputStream refs (scan) | Chunk/network compression helper candidate | INDEXED |

Notes:
- These are signature/name-context hypotheses only. No decompiled method bodies were copied.
- `ByteBuf`/Java-modified-UTF primitive implemented in Rust (`melon-core::binio`) as protocol/NBT foundation; full NBT/packet registry not implemented yet.


## World/chunk cluster (2026-12-15, signature+bytecode evidence)

| Class | Evidence | Role hypothesis | Status |
|---|---|---|---|
| `fd` | implements `xp`; many world methods, entity lists, random, `Saving chunks` string | World/level (confirmed candidate) | INVESTIGATING |
| `yf` | overworld chunk provider; fields k/l/m/n/o/a/b/c noises, q double[], v kd[] biomes; methods a(double[]...) density, a(int,int,byte[],kd[],double[]) shape, a(int,int,byte[],kd[]) surface, b(int,int) chunk | Overworld terrain generator (ChunkProviderGenerate) | INVESTIGATING | density hash matched for reference case; shape/surface partial bytecode-mapped |
| `xv` | fields ug e/f/g, double[] a/b/c, kd[] d; methods a(yy), a(int,int), a(kd[],int,int,int,int), a(double[],int,int,int,int) | BiomeSource / WorldChunkManager candidate | INVESTIGATING | temp formula bytecode-mapped; Rust temp hash matches real jar (seed 12345,0,0,16,16 => 303456976401926490). humidity formula mapped, not jar-hash-validated. biome kd lookup not implemented. |
| `ug` | extends df; cc[] octaves; 2D octave simplex fill | OctaveSimplexNoise2D | VERIFIED (partial) | real-jar hash match for seed-derived case (12345*9871,4 octaves) |
| `cc` | 2D simplex noise (grad table f/g constants) | SimplexNoise2D | INVESTIGATING | used by ug; hash-validated via ug reference case |
| `kd` | biome class; static biome instances a..m; fields p/q top/filler bytes, temp/humidity-ish ints; clinit sets default p=grass,q=dirt and desert/ice-desert sand | Biome | INVESTIGATING | biome selection a(float,float) bytecode-mapped in Rust; top/filler wired (desert/ice=sand). not jar-exec validated (clinit depends on uu) |
| `fv` | base map gen/carver; range=8; seeded by world seed then per-chunk (x*r1+z*r2)^worldSeed | caves::MapGenBase | INVESTIGATING | bytecode-mapped structure; used by yf as u |
| `sq` | extends fv; cave carver; main method picks count/tunnels/rooms | caves::MapGenCaves | INVESTIGATING | main method + 11-arg tunnel/room carve bytecode-mapped; deterministic smoke test; not real-jar reference-validated |
| `lm` | fields `byte[] b`, `wi e/f/g`, `byte[] h` (heightmap), `int j,k` chunk coords, `Map l`, `List[] m` entities; ctor(fd,int,int), get/set block/light/entity methods | Chunk (confirmed by structure) | INVESTIGATING |
| `wi` | `byte[] a`, ctor(int/byte[]), `a(x,y,z)` get nibble, `a(x,y,z,v)` set nibble; bytecode shows index `(x<<11 | z<<7 | y)` nibble packing | NibbleArray (confirmed by bytecode) | INVESTIGATING |
| `eb` | enum with 2 values and int field | EnumSkyBlock (Sky/Block light) candidate | INDEXED |
| `xp` | interface implemented by `fd` | IBlockAccess-like candidate | INDEXED |
| `ld` / `to` | "Chunk file at" strings, DataInput/Output usage | Chunk loader/storage candidates | INDEXED |
| `kx` / `ok` / `uv` | "ChunkCache"/"ServerChunkCache"/"MultiplayerChunkCache" strings | Chunk provider/cache candidates | INDEXED |

Rust implementation started: `melon-core::world::{NibbleArray, Chunk}` with Beta index formula `(y + (z<<7) + (x<<11))` and basic block/meta/light/heightmap access (tested). Full world simulation/lighting/generation not implemented.


## Worldgen/noise cluster (2026-12-15, bytecode+reflection evidence)

| Class | Evidence | Role hypothesis | Status |
|---|---|---|---|
| `xa` | abstract world provider; `b()` returns `new yf(world, seed)`; `a(int)` maps dim 0->rh, -1->wd, 1->ay | WorldProvider | INVESTIGATING |
| `rh` | dim-0 provider (inherits xa.b()) | WorldProviderSurface | INDEXED |
| `wd` | `b()` returns `new qn(world,seed)` | WorldProviderHell | INDEXED |
| `ay` | `b()` returns `new jd(world,seed)` | WorldProviderSky | INDEXED |
| `yf` | implements cl, Random+8x uf noise+fv+kd[] biomes, ctor(fd,long), generates chunks | Overworld ChunkProviderGenerate | INVESTIGATING |
| `qn` | implements cl, Random+6x uf noise, hell shape | Nether ChunkProvider | INDEXED |
| `jd` | implements cl, similar to yf | Sky ChunkProvider | INDEXED |
| `uf` | extends df; ctor(Random,int octaves); has `am[]`; methods a(double,double) and fill methods | NoiseGeneratorOctaves | INVESTIGATING |
| `am` | extends df; ctor(Random) sets xo/yo/zo from nextDouble*256, builds perm[512] via nextInt shuffle; a(double,double,double) | NoiseGeneratorPerlin | INVESTIGATING |
| `df` | abstract base, empty ctor | NoiseGenerator | INDEXED |
| `fv` | has `a(cl,fd,int,int,byte[])`/carves blocks | MapGenBase/Caves candidate | INDEXED |
| `kd` | biome-like class referenced by yf/jd | Biome | INDEXED |

Rust implementation started: `melon-core::noise::{PerlinNoise, OctaveNoise}` + `JavaRandom`.
Parity evidence: reflection harness against real b1.7.3 jar produced reference outputs for am/uf (seed 12345/99); Rust tests match those outputs (5 tests).
