# Calls cross JNI in both directions.
-keep class app.ruztune.player.MainActivity { public void onPlayerMessage(java.lang.String); }
-keep class app.ruztune.player.MediaPlaybackService { native <methods>; }
