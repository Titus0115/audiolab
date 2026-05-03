import { defineConfig } from "@eziapp-org/bridge";

export default defineConfig({
  application: {
    name: "AudioLab",
    package: "com.audiolab.app",
    version: "0.1.0",
    description: "Real-time audio noise reduction application",
    author: "AudioLab Team",
    icon: "icon.png",
  },
  window: {
    title: "AudioLab",
    size: {
      width: 1080,
      height: 720,
    },
    minWidth: 900,
    minHeight: 600,
    position: "center",
    resizable: true,
    maximizable: true,
    minimizable: true,
    backgroundMode: "mica",
    theme: "system",
    accentColor: "system",
  },
});
