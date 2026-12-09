export type TechId = 'rust' | 'php' | 'go' | 'react' | 'vue';

type Props = {
    tech: TechId;
    size?: number;
    className?: string;
};

export function TechLogo({ tech, size = 24, className }: Props) {
    switch (tech) {
        case 'rust':
            return (
                <svg width={size} height={size} viewBox="0 0 32 32" fill="none" className={className} aria-hidden="true">
                    <rect width="32" height="32" rx="8" fill="#1C1917" />
                    <circle cx="16" cy="16" r="10.2" stroke="#F97316" strokeWidth="2.1" strokeDasharray="3.2 2.2" />
                    <circle cx="16" cy="16" r="7.5" stroke="#F97316" strokeWidth="1.6" />
                    <path
                        d="M12.5 20.5V11.5H17.1C18.8 11.5 19.9 12.4 19.9 13.9C19.9 15.1 19.1 15.9 17.9 16.2L20.1 20.5H17.8L15.9 16.5H14.5V20.5H12.5ZM14.5 14.9H16.8C17.5 14.9 17.9 14.5 17.9 13.9C17.9 13.3 17.5 13 16.8 13H14.5V14.9Z"
                        fill="#FFF7ED"
                    />
                </svg>
            );
        case 'php':
            return (
                <svg width={size} height={size} viewBox="0 0 32 32" fill="none" className={className} aria-hidden="true">
                    <rect width="32" height="32" rx="8" fill="#4F5B93" />
                    <ellipse cx="16" cy="16" rx="12.5" ry="7.8" fill="#777BB4" stroke="#E0E7FF" strokeWidth="1.3" />
                    <text
                        x="16"
                        y="19.1"
                        textAnchor="middle"
                        fill="#FFFFFF"
                        fontSize="9.2"
                        fontWeight="800"
                        fontStyle="italic"
                        fontFamily="Inter, system-ui, sans-serif"
                    >
                        php
                    </text>
                </svg>
            );
        case 'go':
            return (
                <svg width={size} height={size} viewBox="0 0 32 32" fill="none" className={className} aria-hidden="true">
                    <rect width="32" height="32" rx="8" fill="#00ADD8" />
                    <path d="M5.5 13.2H9.2M4.5 16.2H8.4M6.2 19.2H9.4" stroke="#E0F7FA" strokeWidth="1.7" strokeLinecap="round" />
                    <text
                        x="19.2"
                        y="20"
                        textAnchor="middle"
                        fill="#FFFFFF"
                        fontSize="12"
                        fontWeight="800"
                        fontStyle="italic"
                        fontFamily="Plus Jakarta Sans, Inter, sans-serif"
                    >
                        Go
                    </text>
                </svg>
            );
        case 'react':
            return (
                <svg width={size} height={size} viewBox="0 0 32 32" fill="none" className={className} aria-hidden="true">
                    <rect width="32" height="32" rx="8" fill="#0B1320" />
                    <circle cx="16" cy="16" r="2.1" fill="#38BDF8" />
                    <ellipse cx="16" cy="16" rx="10.5" ry="4.2" stroke="#38BDF8" strokeWidth="1.5" />
                    <ellipse cx="16" cy="16" rx="10.5" ry="4.2" stroke="#38BDF8" strokeWidth="1.5" transform="rotate(60 16 16)" />
                    <ellipse cx="16" cy="16" rx="10.5" ry="4.2" stroke="#38BDF8" strokeWidth="1.5" transform="rotate(120 16 16)" />
                </svg>
            );
        case 'vue':
            return (
                <svg width={size} height={size} viewBox="0 0 32 32" fill="none" className={className} aria-hidden="true">
                    <rect width="32" height="32" rx="8" fill="#0F1F1C" />
                    <path d="M5.5 8.5H10.1L16 18.8L21.9 8.5H26.5L16 26.5L5.5 8.5Z" fill="#42B883" />
                    <path d="M10.1 8.5H13.8L16 12.4L18.2 8.5H21.9L16 18.8L10.1 8.5Z" fill="#35495E" />
                </svg>
            );
    }
}
