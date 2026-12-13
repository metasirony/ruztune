#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
app=../gen/android/app
main=$app/src/main
package=$main/java/app/ruztune/player
test -f "$package/MainActivity.kt"
cp ./*.kt "$package/"
cp network_security_config.xml "$main/res/xml/"
cp player.pro "$app/"
if [ -f "$main/res/values/ic_launcher_background.xml" ]; then
  sed -i 's/#[0-9A-Fa-f]\{6,8\}/#000000/g' "$main/res/values/ic_launcher_background.xml"
fi
if ! grep -q 'android:networkSecurityConfig' "$main/AndroidManifest.xml"; then
  sed -i '
    /android.permission.INTERNET/a\
    <uses-permission android:name="android.permission.FOREGROUND_SERVICE" />\
    <uses-permission android:name="android.permission.FOREGROUND_SERVICE_MEDIA_PLAYBACK" />\
    <uses-permission android:name="android.permission.WAKE_LOCK" />\
    <uses-permission android:name="android.permission.POST_NOTIFICATIONS" />
    /android:usesCleartextTraffic=/c\
        android:networkSecurityConfig="@xml/network_security_config">\
        <service android:name=".MediaPlaybackService" android:exported="false"\
            android:stopWithTask="true" android:foregroundServiceType="mediaPlayback" />
  ' "$main/AndroidManifest.xml"
fi
grep -q 'android:name=".MediaPlaybackService"' "$main/AndroidManifest.xml"
