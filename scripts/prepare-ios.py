"""Apply local signing and Xcode 27 settings to Tauri's generated project."""
import os
from pathlib import Path
import plistlib
import re
import shutil
import subprocess

root = Path(__file__).resolve().parent.parent
icons = root / 'build/ios-brand-icons'
subprocess.run(['pnpm', 'tauri', 'icon', str(root / 'apps/android/brand/icon-source.png'),
                '--output', str(icons), '--ios-color', '#f8f8f8'], cwd=root, check=True)
apple = root / 'apps/android/src-tauri/gen/apple'
spec = apple / 'project.yml'
text = spec.read_text()
# Tauri 2.11's preserved project template still defaults to iOS 14. Xcode 27
# accepts iOS 15 and later. Reapply after init, without committing generated files.
text = re.sub(r'(\n    iOS: )[^\n]+', r'\g<1>15.0', text)
team = os.environ.get('APPLE_DEVELOPMENT_TEAM', '')
if team and not re.fullmatch(r'[A-Z0-9]{10}', team):
    raise SystemExit('Invalid APPLE_DEVELOPMENT_TEAM')
if team:
    text = re.sub(r'^      DEVELOPMENT_TEAM:.*\n', '', text, flags=re.M)
    text = text.replace('      PRODUCT_NAME:', f'      DEVELOPMENT_TEAM: {team}\n      PRODUCT_NAME:', 1)
spec.write_text(text)
subprocess.run(['xcodegen', 'generate', '--spec', 'project.yml'], cwd=apple, check=True)
shutil.copytree(icons / 'ios', apple / 'Assets.xcassets/AppIcon.appiconset', dirs_exist_ok=True)
info = apple / 'brush-android_iOS/Info.plist'
extra = root / 'apps/android/src-tauri/Info.ios.plist'
properties = plistlib.loads(info.read_bytes())
properties.update(plistlib.loads(extra.read_bytes()))
info.write_bytes(plistlib.dumps(properties, fmt=plistlib.FMT_XML, sort_keys=False))
