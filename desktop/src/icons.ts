import { h, type FunctionalComponent, type SVGAttributes } from 'vue'

/** Mismo trazo que los iconos del kit, que todavía no tiene estos. */
function icon(path: string, extra: SVGAttributes = {}): FunctionalComponent<SVGAttributes> {
  const Icon: FunctionalComponent<SVGAttributes> = (props) =>
    h(
      'svg',
      {
        viewBox: '0 0 24 24',
        width: 20,
        height: 20,
        fill: 'none',
        stroke: 'currentColor',
        'stroke-width': 1.75,
        'stroke-linecap': 'round',
        'stroke-linejoin': 'round',
        'aria-hidden': 'true',
        ...props,
      },
      h('path', { d: path, ...extra }),
    )
  Icon.inheritAttrs = false
  return Icon
}

export const IconStop = icon('M6.5 6.5h11v11h-11z', { fill: 'currentColor' })
export const IconSave = icon('M12 4v11M7.5 11l4.5 4.5 4.5-4.5M4.5 19.5h15')
export const IconMore = icon('M12 5.5v.1M12 12v.1M12 18.5v.1', { 'stroke-width': 3 })
export const IconWave = icon('M4 10v4M8 6.5v11M12 3.5v17M16 7.5v9M20 10v4', { 'stroke-width': 2.25 })
