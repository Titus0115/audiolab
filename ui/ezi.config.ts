import { defineConfig } from "@eziapp-org/bridge";

export default defineConfig({
  application: {
    name: "AudioLab",
    package: "com.audiolab.app",
    version: "0.1.0",
    description: "Real-time audio noise reduction application",
    author: "AudioLab Team",
  },
  window: {
    title: "AudioLab - 实时音频降噪",
    width: 900,
    height: 700,
    minWidth: 600,
    minHeight: 500,
    resizable: true,
    maximizable: true,
    minimizable: true,
    closable: true,
  },
});
