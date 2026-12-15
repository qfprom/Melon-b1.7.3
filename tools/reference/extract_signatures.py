import json, os, subprocess, zipfile, sys
from pathlib import Path

ROOT = Path(r"C:\Users\liqui\Documents\GitHub\Melon b1.7.3")
JAR = Path(r"C:\Users\liqui\AppData\Roaming\PrismLauncher\libraries\com\mojang\minecraft\b1.7.3\minecraft-b1.7.3-client.jar")
JAVAP = r"C:\Program Files\Eclipse Adoptium\jdk-25.0.5.8-hotspot\bin\javap.exe"
OUT = ROOT / "docs/reference/index"
SIG_OUT = OUT / "signatures"

# parse UTF8 constants from class constant pool (minimal parser)
def read_u2(b, i):
    return int.from_bytes(b[i:i+2], 'big'), i+2

def read_u4(b, i):
    return int.from_bytes(b[i:i+4], 'big'), i+4

def parse_utf8_constants(data: bytes):
    # classfile: magic u4, minor u2, major u2, const_pool_count u2, entries...
    if len(data) < 10 or data[:4] != b'\xca\xfe\xba\xbe':
        return []
    i = 8
    count, i = read_u2(data, i)
    strings = []
    # constant pool entries indexed 1..count-1
    idx = 1
    while idx < count:
        tag = data[i]; i += 1
        if tag == 1: # Utf8
            ln, i = read_u2(data, i)
            s = data[i:i+ln]
            i += ln
            try:
                strings.append(s.decode('utf-8'))
            except Exception:
                try:
                    strings.append(s.decode('latin-1'))
                except Exception:
                    pass
            idx += 1
        elif tag in (3,4): # Integer/Float
            i += 4; idx += 1
        elif tag in (5,6): # Long/Double (takes 2 slots)
            i += 8; idx += 2
        elif tag in (7,8,16,19,20): # Class, String, MethodType, Module, Package
            i += 2; idx += 1
        elif tag in (9,10,11,12,17,18): # Fieldref, Methodref, InterfaceMethodref, NameAndType, Dyn, InvokeDyn
            i += 4; idx += 1
        elif tag == 15: # MethodHandle
            i += 3; idx += 1
        else:
            # unknown tag; bail
            break
    return strings

def javap_signature(class_name: str):
    # class_name like net.minecraft.client.Minecraft
    r = subprocess.run([JAVAP, '-private', '-classpath', str(JAR), class_name], capture_output=True, text=True, encoding='utf-8', errors='replace')
    if r.returncode != 0:
        return None, (r.stdout + "\n" + r.stderr).strip()
    return r.stdout, None

def main():
    SIG_OUT.mkdir(parents=True, exist_ok=True)
    z = zipfile.ZipFile(JAR)
    class_entries = [n for n in z.namelist() if n.endswith('.class')]
    # Build string index
    string_index = []
    for name in sorted(class_entries):
        data = z.read(name)
        strings = parse_utf8_constants(data)
        # keep interesting strings only to limit size
        interesting = []
        for s in strings:
            if len(s) == 0: continue
            if any(k in s for k in ['Minecraft', 'Server', 'server', 'chat', 'login', 'handshake', 'Spawn', 'chunk', 'Chunk', 'TileEntity', 'Entity', 'Packet', 'NBT', 'level.dat', 'session.lock', 'player', 'Player', 'furnace', 'craft', 'StepSound', 'terrain.png', 'gui/', 'mob/', '.ogg', 'RCON', 'keepAlive']):
                interesting.append(s[:200])
        if interesting:
            # dedupe while preserving order
            seen=set(); dedup=[]
            for s in interesting:
                if s not in seen:
                    seen.add(s); dedup.append(s)
            string_index.append({'class': name[:-6].replace('/','.'), 'path': name, 'strings': dedup[:50]})
    (OUT / 'string_index.json').write_text(json.dumps({'count': len(string_index), 'classes': string_index}, indent=2), encoding='utf-8')
    print('string_index classes', len(string_index))

    # Signatures for named/entry classes
    targets = [
        'net.minecraft.client.Minecraft',
        'net.minecraft.client.MinecraftApplet',
        'net.minecraft.isom.IsomPreviewApplet',
    ]
    sigs = {}
    for t in targets:
        out, err = javap_signature(t)
        if out:
            p = SIG_OUT / (t + '.txt')
            p.write_text(out, encoding='utf-8')
            sigs[t] = str(p.relative_to(ROOT))
            print('sig ok', t)
        else:
            sigs[t] = {'error': err}
            print('sig fail', t)
    (OUT / 'named_signatures.json').write_text(json.dumps(sigs, indent=2), encoding='utf-8')

    # Also find candidate classes by key strings for mapping seeds
    seeds = {}
    keywords = {
        'minecraft_client': ['net/minecraft/client/Minecraft'],
        'packet': ['Packet'],
        'nbt': ['NBTTag', 'CompressedStreamTools', 'NBT'],
        'chunk_world': ['Chunk', 'World', 'Block', 'Entity'],
        'server': ['MinecraftServer', 'Server'],
    }
    # build a simple name-based seed map
    all_names = [n[:-6].replace('/','.') for n in sorted(class_entries)]
    seeds['named'] = [n for n in all_names if not n.startswith('com.jcraft') and not n.startswith('paulscode') and '/' in n.replace('.','/')]
    # classes containing interesting strings categories
    for k in ['Packet','Entity','World','Chunk','Block','NBT','Server','Player','Gui','TileEntity']:
        seeds[f'contains_{k}'] = [e['class'] for e in string_index if any(k.lower() in s.lower() for s in e['strings'])][:50]
    (OUT / 'mapping_seeds.json').write_text(json.dumps(seeds, indent=2), encoding='utf-8')
    print('mapping_seeds written')

if __name__ == '__main__':
    main()
