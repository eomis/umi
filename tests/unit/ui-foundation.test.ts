import { expect, it } from 'vitest'
import { cn } from '../../src/lib/utils'
import { buttonVariants } from '../../src/ui/buttonVariants'

it('merges prefixed Tailwind utilities without renaming existing semantic classes', () => {
  const value = cn(buttonVariants({ variant: 'icon' }), 'tw:size-9', {
    active: true,
    hidden: false,
  }).split(' ')
  expect(value).toEqual(expect.arrayContaining(['icon', 'tw:size-9', 'active']))
  expect(value).not.toContain('tw:size-8')
  expect(value).not.toContain('hidden')
})
