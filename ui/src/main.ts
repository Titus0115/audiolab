interface IpcMessage {
    type: string;
    is_recording?: boolean;
    noise_reduction_enabled?: boolean;
    noise_reduction_strength?: number;
    samples?: number[];
    sample_rate?: number;
    message?: string;
}

interface AppState {
    isRecording: boolean;
    noiseReductionEnabled: boolean;
    noiseReductionStrength: number;
    isConnected: boolean;
    visualMode: 'waveform' | 'bars' | 'circle';
}

class AudioLabApp {
    private ws: WebSocket | null = null;
    private canvas: HTMLCanvasElement;
    private ctx: CanvasRenderingContext2D;
    private audioBuffer: number[] = [];
    private state: AppState = {
        isRecording: false,
        noiseReductionEnabled: true,
        noiseReductionStrength: 0.8,
        isConnected: false,
        visualMode: 'waveform'
    };
    
    private readonly WS_URL = 'ws://127.0.0.1:9876';
    private readonly BUFFER_SIZE = 1024;
    private readonly MAX_BUFFER_LENGTH = 4096;
    
    constructor() {
        this.canvas = document.getElementById('waveformCanvas') as HTMLCanvasElement;
        const ctx = this.canvas.getContext('2d');
        if (!ctx) throw new Error('Cannot get canvas context');
        this.ctx = ctx;
        
        this.setupCanvas();
        this.bindEvents();
        this.connectWebSocket();
        this.startAnimationLoop();
    }
    
    private setupCanvas(): void {
        const dpr = window.devicePixelRatio || 1;
        const rect = this.canvas.getBoundingClientRect();
        
        this.canvas.width = rect.width * dpr;
        this.canvas.height = rect.height * dpr;
        
        this.ctx.scale(dpr, dpr);
    }
    
    private bindEvents(): void {
        const startBtn = document.getElementById('startBtn') as HTMLButtonElement;
        const stopBtn = document.getElementById('stopBtn') as HTMLButtonElement;
        const noiseToggle = document.getElementById('noiseReductionToggle') as HTMLInputElement;
        const strengthSlider = document.getElementById('strengthSlider') as HTMLInputElement;
        const strengthControl = document.getElementById('strengthControl') as HTMLDivElement;
        
        startBtn.addEventListener('click', () => this.startRecording());
        stopBtn.addEventListener('click', () => this.stopRecording());
        
        noiseToggle.addEventListener('change', (e) => {
            const enabled = (e.target as HTMLInputElement).checked;
            this.setNoiseReduction(enabled);
            
            if (enabled) {
                strengthControl.classList.remove('disabled');
            } else {
                strengthControl.classList.add('disabled');
            }
        });
        
        strengthSlider.addEventListener('input', (e) => {
            const value = parseInt((e.target as HTMLInputElement).value);
            const percentage = value / 100;
            this.setNoiseReductionStrength(percentage);
            
            const valueDisplay = document.getElementById('strengthValue') as HTMLSpanElement;
            valueDisplay.textContent = `${value}%`;
        });
        
        document.querySelectorAll('input[name="visualMode"]').forEach(radio => {
            radio.addEventListener('change', (e) => {
                this.state.visualMode = (e.target as HTMLInputElement).value as 'waveform' | 'bars' | 'circle';
            });
        });
        
        window.addEventListener('resize', () => this.setupCanvas());
    }
    
    private connectWebSocket(): void {
        try {
            this.ws = new WebSocket(this.WS_URL);
            
            this.ws.onopen = () => {
                console.log('WebSocket connected');
                this.updateConnectionStatus(true);
                this.getStatus();
            };
            
            this.ws.onclose = () => {
                console.log('WebSocket disconnected');
                this.updateConnectionStatus(false);
                this.state.isRecording = false;
                this.updateUI();
                
                setTimeout(() => this.connectWebSocket(), 3000);
            };
            
            this.ws.onerror = (error) => {
                console.error('WebSocket error:', error);
            };
            
            this.ws.onmessage = (event) => {
                try {
                    const data = JSON.parse(event.data);
                    this.handleMessage(data);
                } catch (e) {
                    console.error('Failed to parse message:', e);
                }
            };
        } catch (e) {
            console.error('Failed to connect WebSocket:', e);
            setTimeout(() => this.connectWebSocket(), 3000);
        }
    }
    
    private handleMessage(msg: any): void {
        if (msg.type === 'StatusResponse' || msg.is_recording !== undefined) {
            if (msg.is_recording !== undefined) {
                this.state.isRecording = msg.is_recording;
            }
            if (msg.noise_reduction_enabled !== undefined) {
                this.state.noiseReductionEnabled = msg.noise_reduction_enabled;
            }
            if (msg.noise_reduction_strength !== undefined) {
                this.state.noiseReductionStrength = msg.noise_reduction_strength;
            }
            this.updateUI();
        } else if (msg.type === 'AudioData' || msg.samples !== undefined) {
            if (msg.samples && Array.isArray(msg.samples)) {
                this.addAudioData(msg.samples);
            }
        } else if (msg.type === 'Error') {
            console.error('Server error:', msg.message);
        }
    }
    
    private addAudioData(samples: number[]): void {
        this.audioBuffer.push(...samples);
        
        if (this.audioBuffer.length > this.MAX_BUFFER_LENGTH) {
            this.audioBuffer = this.audioBuffer.slice(this.audioBuffer.length - this.MAX_BUFFER_LENGTH);
        }
    }
    
    private sendMessage(msg: object): void {
        if (this.ws && this.ws.readyState === WebSocket.OPEN) {
            this.ws.send(JSON.stringify(msg));
        } else {
            console.warn('WebSocket not connected');
        }
    }
    
    private startRecording(): void {
        this.sendMessage({ type: 'StartRecording' });
        this.state.isRecording = true;
        this.updateUI();
    }
    
    private stopRecording(): void {
        this.sendMessage({ type: 'StopRecording' });
        this.state.isRecording = false;
        this.updateUI();
    }
    
    private setNoiseReduction(enabled: boolean): void {
        this.sendMessage({
            type: 'SetNoiseReduction',
            enabled
        });
        this.state.noiseReductionEnabled = enabled;
    }
    
    private setNoiseReductionStrength(strength: number): void {
        this.sendMessage({
            type: 'SetNoiseReductionStrength',
            strength
        });
        this.state.noiseReductionStrength = strength;
    }
    
    private getStatus(): void {
        this.sendMessage({ type: 'GetStatus' });
    }
    
    private updateConnectionStatus(connected: boolean): void {
        this.state.isConnected = connected;
        const statusSpan = document.querySelector('#connectionStatus .connection-dot') as HTMLSpanElement;
        const textSpan = document.querySelector('#connectionStatus') as HTMLSpanElement;
        
        if (connected) {
            statusSpan.classList.remove('disconnected');
            statusSpan.classList.add('connected');
            textSpan.innerHTML = '<span class="connection-dot connected"></span> 已连接';
        } else {
            statusSpan.classList.remove('connected');
            statusSpan.classList.add('disconnected');
            textSpan.innerHTML = '<span class="connection-dot disconnected"></span> 未连接';
        }
    }
    
    private updateUI(): void {
        const startBtn = document.getElementById('startBtn') as HTMLButtonElement;
        const stopBtn = document.getElementById('stopBtn') as HTMLButtonElement;
        const noiseToggle = document.getElementById('noiseReductionToggle') as HTMLInputElement;
        const strengthSlider = document.getElementById('strengthSlider') as HTMLInputElement;
        const strengthValue = document.getElementById('strengthValue') as HTMLSpanElement;
        const statusText = document.getElementById('statusText') as HTMLSpanElement;
        
        startBtn.disabled = this.state.isRecording;
        stopBtn.disabled = !this.state.isRecording;
        
        noiseToggle.checked = this.state.noiseReductionEnabled;
        
        const strengthPercent = Math.round(this.state.noiseReductionStrength * 100);
        strengthSlider.value = strengthPercent.toString();
        strengthValue.textContent = `${strengthPercent}%`;
        
        const strengthControl = document.getElementById('strengthControl') as HTMLDivElement;
        if (this.state.noiseReductionEnabled) {
            strengthControl.classList.remove('disabled');
        } else {
            strengthControl.classList.add('disabled');
        }
        
        if (this.state.isRecording) {
            statusText.textContent = '🎙️ 录音中...';
        } else {
            statusText.textContent = '准备就绪';
        }
    }
    
    private startAnimationLoop(): void {
        const animate = () => {
            this.drawWaveform();
            requestAnimationFrame(animate);
        };
        animate();
    }
    
    private drawWaveform(): void {
        const width = this.canvas.getBoundingClientRect().width;
        const height = this.canvas.getBoundingClientRect().height;
        
        this.ctx.clearRect(0, 0, width, height);
        
        this.drawGrid(width, height);
        
        if (this.audioBuffer.length === 0) {
            this.drawIdleWaveform(width, height);
            return;
        }
        
        switch (this.state.visualMode) {
            case 'bars':
                this.drawBars(width, height);
                break;
            case 'circle':
                this.drawCircle(width, height);
                break;
            default:
                this.drawWaveformLine(width, height);
        }
    }
    
    private drawGrid(width: number, height: number): void {
        this.ctx.strokeStyle = 'rgba(99, 102, 241, 0.1)';
        this.ctx.lineWidth = 1;
        
        for (let i = 0; i <= 4; i++) {
            const y = (height / 4) * i;
            this.ctx.beginPath();
            this.ctx.moveTo(0, y);
            this.ctx.lineTo(width, y);
            this.ctx.stroke();
        }
        
        for (let i = 0; i <= 8; i++) {
            const x = (width / 8) * i;
            this.ctx.beginPath();
            this.ctx.moveTo(x, 0);
            this.ctx.lineTo(x, height);
            this.ctx.stroke();
        }
        
        this.ctx.strokeStyle = 'rgba(99, 102, 241, 0.3)';
        this.ctx.setLineDash([5, 5]);
        this.ctx.beginPath();
        this.ctx.moveTo(0, height / 2);
        this.ctx.lineTo(width, height / 2);
        this.ctx.stroke();
        this.ctx.setLineDash([]);
    }
    
    private drawIdleWaveform(width: number, height: number): void {
        const centerY = height / 2;
        
        this.ctx.strokeStyle = 'rgba(99, 102, 241, 0.3)';
        this.ctx.lineWidth = 2;
        this.ctx.beginPath();
        this.ctx.moveTo(0, centerY);
        this.ctx.lineTo(width, centerY);
        this.ctx.stroke();
        
        const time = Date.now() / 1000;
        this.ctx.strokeStyle = 'rgba(99, 102, 241, 0.2)';
        this.ctx.lineWidth = 2;
        this.ctx.beginPath();
        
        for (let x = 0; x < width; x++) {
            const amplitude = 15 + Math.sin(time * 2) * 5;
            const y = centerY + Math.sin(x / 50 + time) * amplitude;
            
            if (x === 0) {
                this.ctx.moveTo(x, y);
            } else {
                this.ctx.lineTo(x, y);
            }
        }
        this.ctx.stroke();
    }
    
    private drawWaveformLine(width: number, height: number): void {
        const centerY = height / 2;
        const data = this.audioBuffer;
        const step = data.length / width;
        
        const gradient = this.ctx.createLinearGradient(0, 0, 0, height);
        gradient.addColorStop(0, 'rgba(99, 102, 241, 0.8)');
        gradient.addColorStop(0.5, 'rgba(129, 140, 248, 0.8)');
        gradient.addColorStop(1, 'rgba(99, 102, 241, 0.8)');
        
        this.ctx.strokeStyle = gradient;
        this.ctx.lineWidth = 2;
        this.ctx.beginPath();
        
        for (let i = 0; i < width; i++) {
            const dataIndex = Math.floor(i * step);
            const sample = data[dataIndex] || 0;
            const y = centerY + sample * (height / 2) * 0.8;
            
            if (i === 0) {
                this.ctx.moveTo(i, y);
            } else {
                this.ctx.lineTo(i, y);
            }
        }
        this.ctx.stroke();
        
        this.ctx.lineTo(width, centerY);
        this.ctx.lineTo(0, centerY);
        this.ctx.closePath();
        
        const fillGradient = this.ctx.createLinearGradient(0, 0, 0, height);
        fillGradient.addColorStop(0, 'rgba(99, 102, 241, 0.3)');
        fillGradient.addColorStop(1, 'rgba(99, 102, 241, 0.05)');
        this.ctx.fillStyle = fillGradient;
        this.ctx.fill();
    }
    
    private drawBars(width: number, height: number): void {
        const data = this.audioBuffer;
        const barCount = 64;
        const barWidth = width / barCount - 2;
        const centerY = height / 2;
        
        for (let i = 0; i < barCount; i++) {
            const dataIndex = Math.floor((i / barCount) * data.length);
            const sample = Math.abs(data[dataIndex] || 0);
            const barHeight = sample * height * 0.8;
            
            const gradient = this.ctx.createLinearGradient(0, centerY - barHeight, 0, centerY + barHeight);
            gradient.addColorStop(0, 'rgba(99, 102, 241, 0.9)');
            gradient.addColorStop(0.5, 'rgba(129, 140, 248, 0.9)');
            gradient.addColorStop(1, 'rgba(99, 102, 241, 0.9)');
            
            this.ctx.fillStyle = gradient;
            this.ctx.shadowColor = 'rgba(99, 102, 241, 0.5)';
            this.ctx.shadowBlur = 10;
            
            const x = i * (barWidth + 2);
            this.ctx.fillRect(x, centerY - barHeight, barWidth, barHeight * 2);
        }
        
        this.ctx.shadowBlur = 0;
    }
    
    private drawCircle(width: number, height: number): void {
        const data = this.audioBuffer;
        const centerX = width / 2;
        const centerY = height / 2;
        const baseRadius = Math.min(width, height) / 4;
        const points = 180;
        
        const gradient = this.ctx.createRadialGradient(centerX, centerY, 0, centerX, centerY, baseRadius * 1.5);
        gradient.addColorStop(0, 'rgba(99, 102, 241, 0.8)');
        gradient.addColorStop(0.7, 'rgba(129, 140, 248, 0.5)');
        gradient.addColorStop(1, 'rgba(99, 102, 241, 0.1)');
        
        this.ctx.strokeStyle = gradient;
        this.ctx.lineWidth = 2;
        this.ctx.beginPath();
        
        for (let i = 0; i <= points; i++) {
            const angle = (i / points) * Math.PI * 2 - Math.PI / 2;
            const dataIndex = Math.floor((i / points) * data.length);
            const sample = Math.abs(data[dataIndex] || 0);
            const radius = baseRadius + sample * baseRadius * 0.8;
            
            const x = centerX + Math.cos(angle) * radius;
            const y = centerY + Math.sin(angle) * radius;
            
            if (i === 0) {
                this.ctx.moveTo(x, y);
            } else {
                this.ctx.lineTo(x, y);
            }
        }
        this.ctx.closePath();
        this.ctx.stroke();
        
        this.ctx.fillStyle = gradient;
        this.ctx.globalAlpha = 0.3;
        this.ctx.beginPath();
        this.ctx.arc(centerX, centerY, baseRadius * 0.5, 0, Math.PI * 2);
        this.ctx.fill();
        this.ctx.globalAlpha = 1;
    }
}

document.addEventListener('DOMContentLoaded', () => {
    new AudioLabApp();
});
