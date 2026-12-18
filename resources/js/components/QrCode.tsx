import QRCode from 'qrcode';
import { useEffect, useState } from 'react';

interface QrCodeProps {
    value: string;
    size?: number;
}

export default function QrCode({ value, size = 196 }: QrCodeProps) {
    const [dataUrl, setDataUrl] = useState<string | null>(null);

    useEffect(() => {
        let active = true;

        void QRCode.toDataURL(value, {
            width: size,
            margin: 2,
            errorCorrectionLevel: 'M',
            color: {
                dark: '#09090b',
                light: '#ffffff',
            },
        }).then((url) => {
            if (active) {
                setDataUrl(url);
            }
        });

        return () => {
            active = false;
        };
    }, [value, size]);

    if (!dataUrl) {
        return (
            <div
                style={{ width: size, height: size }}
                className="flex items-center justify-center rounded-xl border border-line bg-surface-elevated text-xs text-ink-subtle"
            >
                Generating QR…
            </div>
        );
    }

    return (
        <div className="inline-block rounded-2xl bg-white p-3 shadow-lg ring-1 ring-zinc-200">
            <img src={dataUrl} alt="Signed QR Ticket" width={size} height={size} className="block rounded-lg" />
        </div>
    );
}
