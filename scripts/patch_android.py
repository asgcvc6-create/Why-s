"""Adjusts the Android project that `tauri android init` generates."""
import pathlib
import re
import shutil

root = pathlib.Path('src-tauri/gen/android/app')

# SDK level and cleartext http
g = root / 'build.gradle.kts'
s = g.read_text()
s = re.sub(r'targetSdk = \d+', 'targetSdk = 34', s)
s = s.replace('manifestPlaceholders["usesCleartextTraffic"] = "false"',
              'manifestPlaceholders["usesCleartextTraffic"] = "true"', 1)
g.write_text(s)

# App name
for f in root.glob('src/main/res/values*/strings.xml'):
    t = f.read_text()
    t = re.sub(r'(<string name="(?:app_name|main_activity_title)">)[^<]*(</string>)', r'\1متصفحي\2', t)
    f.write_text(t)

# Activity that forwards links from other apps to Rust
acts = list(root.rglob('MainActivity.kt'))
assert len(acts) == 1, acts
shutil.copy('scripts/MainActivity.kt', acts[0])
(root / 'proguard-mybrowser.pro').write_text(
    '-keepclasseswithmembernames class com.mybrowser.app.MainActivity { native <methods>; }\n')

# Receive http/https links from other apps (also makes the app selectable as a browser)
m = root / 'src/main/AndroidManifest.xml'
x = m.read_text()
assert x.count('</activity>') == 1
x = x.replace('</activity>', '''<intent-filter>
                <action android:name="android.intent.action.VIEW" />
                <category android:name="android.intent.category.DEFAULT" />
                <category android:name="android.intent.category.BROWSABLE" />
                <data android:scheme="http" />
                <data android:scheme="https" />
            </intent-filter>
        </activity>''')
m.write_text(x)

print(g.read_text())
print(m.read_text())
