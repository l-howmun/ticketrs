import { usePage } from '@inertiajs/react';
import { useCallback } from 'react';

import type { LocaleOption, SharedPageProps } from '../types/ticketing';

export type TranslationParams = Record<string, string | number>;

export function translate(
    messages: Record<string, string> | undefined,
    key: string,
    params?: TranslationParams,
): string {
    const template = messages?.[key] || key;
    if (!params) {
        return template;
    }

    return template.replace(/:([a-zA-Z0-9_]+)/g, (match, name: string) => {
        if (Object.hasOwn(params, name)) {
            return String(params[name]);
        }
        return match;
    });
}

export interface UseI18nResult {
    t: (key: string, params?: TranslationParams) => string;
    locale: string;
    htmlLang: string;
    intlLocale: string;
    availableLocales: LocaleOption[];
}

export function useI18n(): UseI18nResult {
    const { props } = usePage<SharedPageProps>();
    const i18n = props.i18n;
    const messages = i18n?.messages;
    const locale = i18n?.locale ?? 'en';
    const htmlLang = i18n?.htmlLang ?? 'en';
    const intlLocale = i18n?.intlLocale ?? props.site?.defaultLocale ?? 'en-MY';
    const availableLocales = i18n?.availableLocales ?? [];

    const t = useCallback((key: string, params?: TranslationParams) => translate(messages, key, params), [messages]);

    return { t, locale, htmlLang, intlLocale, availableLocales };
}
