import { cva, type VariantProps } from 'class-variance-authority'

// Keep legacy native controls and the Vue components on the same surfaces.
export const buttonVariants = cva(
  'tw:inline-flex tw:shrink-0 tw:items-center tw:justify-center tw:select-none tw:disabled:pointer-events-none',
  {
    variants: {
      variant: {
        plain: 'btn',
        primary: 'primary tw:bg-primary tw:text-primary-foreground',
        ghost: 'ghost tw:text-muted-foreground',
        icon: 'icon tw:size-8 tw:rounded-control',
        accent: 'primary',
      },
    },
    defaultVariants: { variant: 'plain' },
  },
)
export type ButtonVariant = NonNullable<VariantProps<typeof buttonVariants>['variant']>
