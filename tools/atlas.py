"""Build indexed lossless or compact WebP frames for Windows resources."""
import concurrent.futures
import io
import os
import struct
import sys
import zlib
from pathlib import Path

import numpy as np
from PIL import Image

out = Path(sys.argv[1])
root = Path('src/renderer/src/assets/frames')
lite = 'CARGO_FEATURE_LITE' in os.environ
hd = 'CARGO_FEATURE_LITE_HD' in os.environ
interval = 1 if lite else 16


def encode_lite(image):
    frame = image.convert('RGBA')
    if not hd:
        frame = frame.resize((192, 192), Image.Resampling.LANCZOS)
    frame.putalpha(frame.getchannel('A').point(lambda a: round(a / 17) * 17))
    buf = io.BytesIO()
    frame.save(buf, 'WEBP', quality=57 if hd else 36, method=4)
    return buf.getvalue()


def pack(folder):
    frames = sorted(folder.glob('*.png'))
    dest = out / (folder.name + '.atlas')
    offsets = [4 * (len(frames) + 1)]
    with dest.open('wb') as stream:
        stream.seek(offsets[0])
        for i, path in enumerate(frames):
            if path.name != f'{folder.name}_{i:03}.png':
                raise ValueError(path)
            with Image.open(path) as image:
                if image.size != (300, 300):
                    raise ValueError(path)
                if lite:
                    stream.write(encode_lite(image))
                    offsets.append(stream.tell())
                    continue
                current = np.asarray(image.convert('RGBA'))
            # Independent keyframes bound the cost of seeking after a skipped tick.
            data = current if i % interval == 0 else current - previous
            stream.write(zlib.compress(data.tobytes(), 5))
            offsets.append(stream.tell())
            previous = current
        stream.seek(0)
        stream.write(struct.pack(f'<{len(offsets)}I', *offsets))
    return folder.name, len(frames)


with concurrent.futures.ThreadPoolExecutor(max_workers=min(8, os.cpu_count() or 1)) as pool:
    clips = list(pool.map(pack, sorted(p for p in root.iterdir() if p.is_dir())))
with Image.open('resources/icon.png') as icon:
    icon.save(out / 'pet.ico', sizes=[(s, s) for s in (16, 20, 24, 32, 40, 48, 64, 128, 256)])
with (out / 'pet.rc').open('w') as rc, (out / 'index.rs').open('w') as rs:
    print('#include "focus.rc"', file=rc)
    print('1 ICON "pet.ico"', file=rc)
    print(f'const INTERVAL: usize = {interval};', file=rs)
    print('const CLIPS: &[(&str, usize, usize)] = &[', file=rs)
    for rid, (name, count) in enumerate(clips, 101):
        print(f'{rid} RCDATA "{name}.atlas"', file=rc)
        print(f'("{name}", {rid}, {count}),', file=rs)
    print('];', file=rs)
