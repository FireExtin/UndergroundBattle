"""Refresh the published JPEGs and scan index from the archived originals."""
import hashlib
import io
import json
from pathlib import Path

from PIL import Image, ImageCms, ImageOps

root = Path(__file__).resolve().parents[1]
public = root / 'web/public'
specs = json.loads((root / 'docs/factions/card-specifications.json').read_bytes())['cards']
index_file = public / 'card-scans.json'
index = json.loads(index_file.read_bytes())
srgb = ImageCms.createProfile('sRGB')
for face in sorted((public / 'cards').glob('*.jpg')):
    source = root / specs[face.stem]['sourceVerification']['imagePath']
    with Image.open(source) as image:
        image = ImageOps.exif_transpose(image)
        profile = image.info.get('icc_profile')
        if profile:
            image = ImageCms.profileToProfile(image, ImageCms.ImageCmsProfile(io.BytesIO(profile)), srgb, outputMode='RGB')
        else:
            image = image.convert('RGB')
        image.thumbnail((1120, 1120), Image.Resampling.LANCZOS)
        # Replacing the directory entry also preserves the master when a new face starts as a symlink.
        temporary = face.with_suffix('.new')
        image.save(temporary, 'JPEG', quality=85, subsampling=0, optimize=True, progressive=True)
        temporary.replace(face)

for scan in index.values():
    scan['sha256'] = hashlib.sha256((public / scan['url'].lstrip('/')).read_bytes()).hexdigest()
index_file.write_text(json.dumps(index, ensure_ascii=False, indent=2) + '\n')
