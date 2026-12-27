// Counts what the setup makes: "1024 of 37977 programs (2%), about 9 minutes left".
export class ShaderStats {
  done: number | null = null
  total: number | null = null

  ingest(text: string): boolean {
    const counts = text.match(/^\s*(\d+) of (\d+) programs \(\d+%\)/)
    if (!counts) return false
    this.done = Number(counts[1])
    this.total = Number(counts[2])
    return true
  }

  summary(interrupted: boolean, t: (text: string) => string = text => text, locale?: string): string {
    const incomplete = interrupted || (this.done != null && this.total != null && this.done < this.total)
    const parts = [incomplete ? t('Setup incomplete') : t('Setup finished')]
    if (this.done != null && this.total != null) {
      parts.push(t('Processed') + ' ' + this.done.toLocaleString(locale) + ' / ' + this.total.toLocaleString(locale))
    }
    return parts.join(' · ')
  }
}
