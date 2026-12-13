import { defineRecipe, defineSlotRecipe } from '@pandacss/dev';

// Recipes for the atomic primitives of the workbench chrome (task 095 T1).
//
// Every value here comes from `design/system.md`: semantic colors (`sel`, `cut`, `ok`, `textDim`…),
// geometry tokens (`radius-control`), text styles (`caption`, `label`, `small`, `mono`) and the
// border hierarchy (primary `border`, tertiary `hairline`). The artboard
// `design/camcraft-workbench-v2/02-floating-studio.html` is the visual reference; where the artboard
// and `design/system.md` disagree on a token, the system wins and the divergence is reported, not
// patched here.
//
// `atomButton` is a separate recipe from the existing `button` recipe in `camcraft.preset.ts`
// because the preset's `primary` variant is the `Sel` accent used by the start screen, while the
// artboard's primary CAM action («Generar plan») is the `Cut` accent (system.md: `Cut` = toolpath
// cut / primary fabrication action). Rewriting the preset variant would have changed the running
// start screen, which is out of scope for T1.

const focusRing = {
  outline: '2px solid',
  outlineColor: 'sel',
  outlineOffset: '-1px'
};

export const iconRecipe = defineRecipe({
  className: 'icon',
  description: 'Camcraft inline icon (solid, filled in currentColor)',
  base: {
    flex: 'none',
    fill: 'currentColor'
  },
  variants: {
    size: {
      sm: { w: '14px', h: '14px' },
      md: { w: '16px', h: '16px' },
      lg: { w: '24px', h: '24px' }
    }
  },
  defaultVariants: { size: 'md' }
});

export const iconButtonRecipe = defineRecipe({
  className: 'iconButton',
  description: 'Camcraft square icon-only button',
  base: {
    display: 'grid',
    placeItems: 'center',
    flex: 'none',
    border: '1px solid transparent',
    borderRadius: 'control',
    background: 'transparent',
    color: 'textDim',
    cursor: 'pointer',
    transition: 'background 120ms ease, color 120ms ease',
    _hover: { background: 'raised', color: 'textHi' },
    _focusVisible: focusRing,
    _disabled: { opacity: '0.5', cursor: 'not-allowed' }
  },
  variants: {
    size: {
      sm: { w: '24px', h: '24px' },
      md: { w: '30px', h: '30px' }
    }
  },
  defaultVariants: { size: 'md' }
});

export const atomButtonRecipe = defineRecipe({
  className: 'atomButton',
  description: 'Camcraft labelled button (primary/secondary/ghost)',
  base: {
    display: 'inline-flex',
    alignItems: 'center',
    justifyContent: 'center',
    gap: '6px',
    border: '1px solid',
    borderRadius: 'control',
    fontFamily: 'sans',
    fontWeight: '500',
    lineHeight: '1.4',
    cursor: 'pointer',
    whiteSpace: 'nowrap',
    transition:
      'background 120ms ease, color 120ms ease, border-color 120ms ease',
    _focusVisible: focusRing,
    _disabled: { opacity: '0.5', cursor: 'not-allowed' }
  },
  variants: {
    variant: {
      primary: {
        color: 'cut',
        borderColor: 'cut/28',
        background: 'cutSoft',
        _hover: { color: 'cut', background: 'cut/22' }
      },
      secondary: {
        color: 'text',
        borderColor: 'border',
        background: 'panel',
        _hover: { color: 'textHi', background: 'raised' }
      },
      ghost: {
        color: 'textDim',
        borderColor: 'transparent',
        background: 'transparent',
        _hover: { color: 'textHi', background: 'raised' }
      }
    },
    size: {
      sm: { h: '28px', px: '10px', fontSize: '12px' },
      md: { h: '30px', px: '12px', fontSize: '13px' }
    }
  },
  defaultVariants: { variant: 'secondary', size: 'md' }
});

export const statusDotRecipe = defineRecipe({
  className: 'statusDot',
  description: 'Camcraft tonal status dot',
  base: {
    w: '8px',
    h: '8px',
    borderRadius: '999px',
    flex: 'none'
  },
  variants: {
    // Only roles that exist in `design/system.md` are available. The artboard also draws copper
    // (#c47a2c) and drill (#7cc7ff) dots; those two literals have no design-system token, so they
    // are reported instead of invented here.
    tone: {
      neutral: { background: 'border' },
      ok: { background: 'ok' },
      selected: { background: 'sel' },
      draft: { background: 'textOff' },
      cut: { background: 'cut' },
      warn: { background: 'warn' },
      danger: { background: 'danger' }
    }
  },
  defaultVariants: { tone: 'neutral' }
});

export const keyHintRecipe = defineRecipe({
  className: 'keyHint',
  description: 'Camcraft keyboard shortcut chip',
  base: {
    display: 'inline-flex',
    alignItems: 'center',
    flex: 'none',
    px: '5px',
    py: '1px',
    borderRadius: 'control',
    border: '1px solid',
    borderColor: 'hairline',
    background: 'raised',
    color: 'textOff',
    textStyle: 'mono',
    whiteSpace: 'nowrap'
  }
});

export const panelSectionRecipe = defineSlotRecipe({
  className: 'panelSection',
  slots: ['root', 'head', 'title', 'rule', 'count', 'body'],
  base: {
    root: { mb: '12px', _last: { mb: '0' } },
    head: {
      display: 'flex',
      alignItems: 'center',
      gap: '8px',
      px: '4px',
      mb: '6px'
    },
    title: {
      m: '0',
      flex: 'none',
      textStyle: 'caption',
      color: 'textOff'
    },
    rule: {
      flex: '1',
      h: '1px',
      background: 'hairline',
      opacity: '0.9'
    },
    count: {
      flex: 'none',
      textStyle: 'mono',
      color: 'textOff',
      whiteSpace: 'nowrap'
    },
    body: { display: 'grid', gap: '1px' }
  }
});

export const panelRowRecipe = defineSlotRecipe({
  className: 'panelRow',
  slots: ['root', 'label', 'meta'],
  base: {
    root: {
      w: '100%',
      minH: '28px',
      display: 'flex',
      alignItems: 'center',
      gap: '8px',
      px: '8px',
      py: '6px',
      borderRadius: 'control',
      border: 'none',
      background: 'transparent',
      color: 'text',
      textAlign: 'left',
      fontFamily: 'sans',
      _focusVisible: focusRing
    },
    label: {
      flex: '1',
      minW: '0',
      overflow: 'hidden',
      textOverflow: 'ellipsis',
      whiteSpace: 'nowrap',
      textStyle: 'small'
    },
    meta: {
      flex: 'none',
      ml: 'auto',
      textStyle: 'mono',
      color: 'textOff',
      whiteSpace: 'nowrap'
    }
  },
  variants: {
    interactive: {
      true: { root: { cursor: 'pointer', _hover: { background: 'raised' } } },
      false: {}
    },
    selected: {
      true: {
        root: { background: 'selSoft', color: 'textHi' }
      },
      false: {}
    }
  },
  compoundVariants: [
    {
      interactive: true,
      selected: true,
      css: { root: { _hover: { background: 'selSoft' } } }
    }
  ],
  defaultVariants: { interactive: false, selected: false }
});

export const commandSearchRecipe = defineSlotRecipe({
  className: 'commandSearch',
  description: 'Camcraft command search field',
  slots: ['root', 'field', 'reason'],
  base: {
    root: {
      w: '380px',
      maxW: '40vw',
      h: '30px',
      display: 'flex',
      alignItems: 'center',
      gap: '8px',
      px: '10px',
      borderRadius: 'control',
      border: '1px solid',
      borderColor: 'border',
      background: 'app',
      color: 'textDim',
      _focusWithin: {
        borderColor: 'sel',
        boxShadow: '0 0 0 2px token(colors.selSoft)'
      }
    },
    field: {
      flex: '1',
      minW: '0',
      border: 'none',
      background: 'transparent',
      color: 'text',
      textStyle: 'small',
      _placeholder: { color: 'textOff' },
      _focus: { outline: 'none' },
      // A field with no query handler is `disabled`: say so in the cursor instead of inviting a
      // click that cannot do anything.
      _disabled: { color: 'textOff', cursor: 'not-allowed' }
    },
    // The reason a field without `onquery` is unavailable. It is rendered as text (never a
    // colour-only hint) and referenced by the field's `aria-describedby`; it shrinks before the
    // field does so the artboard placeholder stays readable.
    reason: {
      flex: '0 1 auto',
      minW: '0',
      maxW: '60%',
      overflow: 'hidden',
      textOverflow: 'ellipsis',
      whiteSpace: 'nowrap',
      textStyle: 'small',
      color: 'textOff'
    }
  }
});

// --- Ribbon toolbar (124 T1 + T2, S3; 137 T3, S4) ----------------------------------------------
// Geometry (137 S4, "max legibility"): the band is 80px (112px total − 32px tab strip). A group is
// a 62px commands row plus a 14px caption (76px, centred in the 80px band). A big command is at
// least 72px wide (it grows to the label, never clips it) and 62px high, with two fixed rows —
// 26px glyph and 14px label — a 7px gap and 8px horizontal padding; the fixed row pair keeps the
// 12px/1 label from ever overlapping the 24px glyph (S1). The collapsed strip keeps the 28×24
// icon-only mini command.

export const ribbonCommandRecipe = defineRecipe({
  className: 'ribbonCommand',
  description: 'Camcraft ribbon command (big labelled or mini icon-only)',
  base: {
    display: 'grid',
    alignContent: 'center',
    justifyItems: 'center',
    gap: '7px',
    flex: 'none',
    border: '1px solid transparent',
    borderRadius: 'panel',
    background: 'transparent',
    color: 'text',
    fontFamily: 'sans',
    cursor: 'pointer',
    transition:
      'background 120ms ease, color 120ms ease, border-color 120ms ease',
    // The visible label is dimmer than the glyph until the command is hovered.
    '& span': {
      fontSize: '12px',
      lineHeight: '1',
      color: 'textDim',
      whiteSpace: 'nowrap'
    },
    _hover: {
      background: 'raised',
      borderColor: 'hairline',
      '& span': { color: 'text' }
    },
    _focusVisible: focusRing,
    _disabled: {
      color: 'textOff',
      cursor: 'not-allowed',
      '& span': { color: 'textOff' },
      _hover: { background: 'transparent', borderColor: 'transparent' }
    }
  },
  variants: {
    size: {
      big: {
        minW: '72px',
        h: '62px',
        gridTemplateRows: '26px 14px',
        px: '8px'
      },
      mini: { w: '28px', h: '24px', gridTemplateRows: '14px' }
    },
    // The primary CAM action (`Generate plan`) wears the Cut accent the design system reserves for
    // toolpath/fabrication: cut text on a cutSoft wash. It never turns into a grey hover surface,
    // and a disabled primary keeps the accent dimmed instead of pretending to be a normal command.
    tone: {
      default: {},
      cut: {
        color: 'cut',
        background: 'cutSoft',
        '& span': { color: 'cut' },
        _hover: {
          color: 'cut',
          background: 'cut/22',
          '& span': { color: 'cut' }
        },
        _disabled: {
          color: 'cut',
          opacity: '0.5',
          background: 'cutSoft',
          '& span': { color: 'cut' },
          _hover: { background: 'cutSoft' }
        }
      }
    }
  },
  defaultVariants: { size: 'big', tone: 'default' }
});

export const ribbonTabRecipe = defineRecipe({
  className: 'ribbonTab',
  description: 'Camcraft ribbon tab (active indicator drawn in CSS)',
  base: {
    h: '32px',
    px: '12px',
    display: 'inline-flex',
    alignItems: 'center',
    flex: 'none',
    border: 'none',
    borderBottom: '2px solid transparent',
    background: 'transparent',
    color: 'textDim',
    fontFamily: 'sans',
    fontSize: '12px',
    fontWeight: '500',
    cursor: 'pointer',
    transition: 'color 120ms ease, border-color 120ms ease',
    _hover: { color: 'text' },
    _focusVisible: focusRing
  },
  variants: {
    // The 2px bottom indicator is the same recipe's selected variant: not a second prop.
    selected: {
      true: { color: 'textHi', borderBottomColor: 'sel' },
      false: {}
    }
  },
  defaultVariants: { selected: false }
});

export const ribbonGroupRecipe = defineSlotRecipe({
  className: 'ribbonGroup',
  description: 'Camcraft ribbon command group (commands row plus its caption)',
  slots: ['root', 'row', 'caption'],
  base: {
    root: {
      display: 'grid',
      gridTemplateRows: '62px 14px',
      alignContent: 'center',
      px: '10px',
      flex: 'none',
      borderLeft: '1px solid',
      borderColor: 'hairline'
    },
    row: { display: 'flex', alignItems: 'center', gap: '2px' },
    caption: {
      alignSelf: 'center',
      fontSize: '10px',
      lineHeight: '1',
      letterSpacing: '.09em',
      textTransform: 'uppercase',
      color: 'textOff',
      whiteSpace: 'nowrap'
    }
  }
});

export const primitiveRecipes = {
  icon: iconRecipe,
  iconButton: iconButtonRecipe,
  atomButton: atomButtonRecipe,
  statusDot: statusDotRecipe,
  keyHint: keyHintRecipe,
  ribbonCommand: ribbonCommandRecipe,
  ribbonTab: ribbonTabRecipe
};

export const primitiveSlotRecipes = {
  panelSection: panelSectionRecipe,
  panelRow: panelRowRecipe,
  commandSearch: commandSearchRecipe,
  ribbonGroup: ribbonGroupRecipe
};
