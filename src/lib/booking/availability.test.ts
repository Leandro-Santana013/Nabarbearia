import { describe, expect, it } from 'vitest'
import {
  availabilityFromApi,
  demoAvailability,
  getDateOptions,
  getTimeSlots,
  realAvailability,
} from './availability'

describe('booking availability', () => {
  it('marks closed days only when operational mode is false', () => {
    // 2026-11-29 is a Sunday
    const sunday = new Date('2026-11-29T12:00:00-03:00')
    const clientDays = getDateOptions(sunday, 3, false)
    const operationalDays = getDateOptions(sunday, 3, true)

    expect(clientDays).toHaveLength(3)
    expect(operationalDays.every((day) => !day.closed)).toBe(true)
  })

  it('returns no time slots for invalid date or non-positive/non-integer duration', () => {
    const now = new Date('2026-11-30T08:00:00-03:00')
    expect(getTimeSlots('', now, 60)).toEqual([])
    expect(getTimeSlots('2026-11-30', now, 0)).toEqual([])
    expect(getTimeSlots('2026-11-30', now, -30)).toEqual([])
    expect(getTimeSlots('2026-11-30', now, 45.5)).toEqual([])
  })

  it('filters invalid or other-date API slots, deduplicates by time, and sorts chronologically', () => {
    const now = new Date('2026-11-30T10:00:00-03:00')
    const slots = availabilityFromApi(
      [
        { barber_id: 'b2', starts_at: '2026-11-30T14:00:00-03:00', ends_at: '2026-11-30T14:30:00-03:00' },
        { barber_id: 'b1', starts_at: '2026-11-30T09:00:00-03:00', ends_at: '2026-11-30T09:30:00-03:00' },
        // Invalid: empty barber_id
        { barber_id: '', starts_at: '2026-11-30T11:00:00-03:00', ends_at: '2026-11-30T11:30:00-03:00' },
        // Invalid: ends before starts
        { barber_id: 'b1', starts_at: '2026-11-30T12:00:00-03:00', ends_at: '2026-11-30T11:30:00-03:00' },
        // Different date
        { barber_id: 'b1', starts_at: '2026-12-01T11:00:00-03:00', ends_at: '2026-12-01T11:30:00-03:00' },
      ],
      '2026-11-30',
      now,
    )

    expect(slots).toHaveLength(2)
    expect(slots[0]).toMatchObject({ time: '09:00', disabled: true, barberId: 'b1' })
    expect(slots[1]).toMatchObject({ time: '14:00', disabled: false, barberId: 'b2' })
  })

  it('exposes real and demo availability sources with expected kinds', async () => {
    const real = realAvailability(async () => [])
    const demo = demoAvailability(30)

    expect(real.kind).toBe('real')
    expect(demo.kind).toBe('demo')
    expect(await real.load('2026-11-30')).toEqual([])
    expect(await demo.load('2026-11-30')).toEqual([])
  })
})
